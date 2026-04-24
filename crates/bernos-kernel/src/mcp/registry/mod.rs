pub(crate) mod capabilities;
pub(crate) mod import;
pub(crate) mod manual;
pub(crate) mod models;

use std::collections::BTreeMap;

use thiserror::Error;

use crate::config::McpServerConfig;
use crate::mcp::catalog::models::McpCatalogServerPackage;
use crate::mcp::registry::import::{
    build_registry_import_record, ManagedMcpImportError, ManagedMcpImportSpec,
};
use crate::mcp::registry::manual::{build_manual_record, ManagedMcpManualSpec};
use crate::mcp::registry::models::{ManagedMcpGlobalState, ManagedMcpServerRecord};
use crate::storage::{
    current_timestamp_ms, StorageError, StorageService, StoredManagedMcpServerRecord,
};

pub(crate) struct ManagedMcpRegistry {
    servers: BTreeMap<String, ManagedMcpServerRecord>,
}

#[derive(Debug, Error)]
pub(crate) enum ManagedMcpRegistryError {
    #[error("{0}")]
    Storage(#[from] StorageError),

    #[error("failed to decode managed MCP server record '{server_id}': {source}")]
    DecodeRecord {
        server_id: String,
        #[source]
        source: serde_json::Error,
    },

    #[error("failed to encode managed MCP server record '{server_id}': {source}")]
    EncodeRecord {
        server_id: String,
        #[source]
        source: serde_json::Error,
    },

    #[error("{0}")]
    Import(#[from] ManagedMcpImportError),

    #[error("managed MCP server '{server_id}' already exists")]
    AlreadyExists { server_id: String },

    #[error("managed MCP server '{server_id}' was not found")]
    NotFound { server_id: String },
}

impl ManagedMcpRegistry {
    pub(crate) fn load(
        storage: &mut StorageService,
        legacy_servers: &[McpServerConfig],
    ) -> Result<Self, ManagedMcpRegistryError> {
        let mut servers = BTreeMap::new();

        for stored in storage.load_managed_mcp_servers()? {
            let mut record = decode_managed_server(&stored)?;
            let config_seed = legacy_servers
                .iter()
                .find(|legacy| legacy.id == record.server_id);
            if record.backfill_missing_config_seed_capability_bindings(config_seed) {
                record.updated_at_ms = current_timestamp_ms();
                persist_managed_server(storage, &record)?;
            }
            servers.insert(record.server_id.clone(), record);
        }

        for legacy in legacy_servers {
            if legacy.id.trim().is_empty() || servers.contains_key(&legacy.id) {
                continue;
            }

            let seeded = ManagedMcpServerRecord::from_config_seed(legacy, current_timestamp_ms());
            persist_managed_server(storage, &seeded)?;
            servers.insert(seeded.server_id.clone(), seeded);
        }

        Ok(Self { servers })
    }

    pub(crate) fn servers(&self) -> impl Iterator<Item = &ManagedMcpServerRecord> {
        self.servers.values().filter(|record| !record.removed)
    }

    pub(crate) fn server_count(&self) -> usize {
        self.servers().count()
    }

    pub(crate) fn server(&self, server_id: &str) -> Option<&ManagedMcpServerRecord> {
        self.servers.get(server_id).filter(|record| !record.removed)
    }

    pub(crate) fn globally_enabled_server_configs(&self) -> Vec<McpServerConfig> {
        self.servers
            .values()
            .filter_map(ManagedMcpServerRecord::to_runtime_config)
            .collect()
    }

    #[allow(dead_code)]
    pub(crate) fn import_registry_package(
        &mut self,
        storage: &mut StorageService,
        package: &McpCatalogServerPackage,
        spec: &ManagedMcpImportSpec,
    ) -> Result<&ManagedMcpServerRecord, ManagedMcpRegistryError> {
        let record = build_registry_import_record(package, spec, current_timestamp_ms())?;
        self.insert_record(storage, record)
    }

    pub(crate) fn create_manual_server(
        &mut self,
        storage: &mut StorageService,
        spec: &ManagedMcpManualSpec,
    ) -> Result<&ManagedMcpServerRecord, ManagedMcpRegistryError> {
        let record = build_manual_record(spec, current_timestamp_ms())?;
        self.insert_record(storage, record)
    }

    fn insert_record(
        &mut self,
        storage: &mut StorageService,
        record: ManagedMcpServerRecord,
    ) -> Result<&ManagedMcpServerRecord, ManagedMcpRegistryError> {
        if self
            .servers
            .get(&record.server_id)
            .is_some_and(|existing| !existing.removed)
        {
            return Err(ManagedMcpRegistryError::AlreadyExists {
                server_id: record.server_id.clone(),
            });
        }
        persist_managed_server(storage, &record)?;
        let server_id = record.server_id.clone();
        self.servers.insert(server_id.clone(), record);
        Ok(self
            .servers
            .get(&server_id)
            .expect("managed MCP record inserted"))
    }

    pub(crate) fn update_server<F>(
        &mut self,
        storage: &mut StorageService,
        server_id: &str,
        update: F,
    ) -> Result<&ManagedMcpServerRecord, ManagedMcpRegistryError>
    where
        F: FnOnce(&mut ManagedMcpServerRecord) -> Result<(), ManagedMcpRegistryError>,
    {
        let mut record =
            self.server(server_id)
                .cloned()
                .ok_or_else(|| ManagedMcpRegistryError::NotFound {
                    server_id: server_id.to_string(),
                })?;
        update(&mut record)?;
        record.updated_at_ms = current_timestamp_ms();
        persist_managed_server(storage, &record)?;
        self.servers.insert(server_id.to_string(), record);
        Ok(self
            .server(server_id)
            .expect("managed MCP record remains present after update"))
    }

    pub(crate) fn remove_server(
        &mut self,
        storage: &mut StorageService,
        server_id: &str,
    ) -> Result<(), ManagedMcpRegistryError> {
        let mut record =
            self.server(server_id)
                .cloned()
                .ok_or_else(|| ManagedMcpRegistryError::NotFound {
                    server_id: server_id.to_string(),
                })?;
        record.removed = true;
        record.default_global_state = ManagedMcpGlobalState::InstalledDisabled;
        record.updated_at_ms = current_timestamp_ms();
        persist_managed_server(storage, &record)?;
        self.servers.insert(server_id.to_string(), record);
        Ok(())
    }
}

fn decode_managed_server(
    stored: &StoredManagedMcpServerRecord,
) -> Result<ManagedMcpServerRecord, ManagedMcpRegistryError> {
    serde_json::from_str(&stored.record_json).map_err(|source| {
        ManagedMcpRegistryError::DecodeRecord {
            server_id: stored.server_id.clone(),
            source,
        }
    })
}

fn persist_managed_server(
    storage: &mut StorageService,
    record: &ManagedMcpServerRecord,
) -> Result<(), ManagedMcpRegistryError> {
    let record_json =
        serde_json::to_string(record).map_err(|source| ManagedMcpRegistryError::EncodeRecord {
            server_id: record.server_id.clone(),
            source,
        })?;

    storage.upsert_managed_mcp_server(&StoredManagedMcpServerRecord {
        server_id: record.server_id.clone(),
        source_kind: record.source_kind.as_str().to_string(),
        provider_id: record.provider_id.clone(),
        package_ref: record.package_ref.clone(),
        display_name: record.display_name.clone(),
        default_global_state: record.default_global_state.as_str().to_string(),
        discovery_status: record.discovery_status.as_str().to_string(),
        record_json,
        created_at_ms: record.created_at_ms,
        updated_at_ms: record.updated_at_ms,
    })?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use crate::config::{McpServerConfig, McpTransportConfig, McpTrustLevel};
    use crate::mcp::catalog::models::{
        McpCatalogInstallTemplate, McpCatalogRequirementField, McpCatalogServerPackage,
        McpCatalogToolSummary, McpCatalogTransportTemplate,
    };
    use crate::mcp::registry::import::ManagedMcpImportSpec;
    use crate::mcp::registry::models::{
        ManagedMcpGlobalState, ManagedMcpServerRecord, ManagedMcpSourceKind,
    };
    use crate::storage::StorageService;

    use super::ManagedMcpRegistry;

    #[test]
    fn load_imports_missing_legacy_servers_once() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system time")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("bernos-managed-mcp-{unique}"));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let db_path = dir.join("bernos.db");
        let mut storage = StorageService::open(&db_path).expect("open storage");

        let legacy = McpServerConfig {
            id: "github-main".to_string(),
            label: Some("GitHub".to_string()),
            enabled: false,
            capability_categories: Vec::new(),
            tool_prefix: Some("github".to_string()),
            exposed_tools: vec!["repo_read".to_string()],
            default_allowlisted: true,
            approval_required: true,
            roots_enabled: false,
            trust_level: McpTrustLevel::Trusted,
            transport: McpTransportConfig::Stdio {
                command: "npx".to_string(),
                args: vec![
                    "-y".to_string(),
                    "@modelcontextprotocol/server-github".to_string(),
                ],
                cwd: None,
                env: Default::default(),
                timeout_ms: 2_000,
            },
        };

        let registry = ManagedMcpRegistry::load(&mut storage, std::slice::from_ref(&legacy))
            .expect("load registry");
        assert_eq!(registry.server_count(), 1);

        let record = registry.servers().next().expect("seeded record");
        assert_eq!(record.server_id, "github-main");
        assert_eq!(record.source_kind, ManagedMcpSourceKind::ConfigSeed);
        assert_eq!(record.capability_bindings.len(), 1);
        assert_eq!(record.capability_bindings[0].category, "repository_hosting");

        let reopened = ManagedMcpRegistry::load(&mut storage, &[legacy]).expect("reload registry");
        assert_eq!(reopened.server_count(), 1);

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn removed_config_seed_does_not_reimport_on_next_boot() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system time")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("bernos-managed-mcp-remove-{unique}"));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let db_path = dir.join("bernos.db");
        let mut storage = StorageService::open(&db_path).expect("open storage");

        let legacy = McpServerConfig {
            id: "github-main".to_string(),
            label: Some("GitHub".to_string()),
            enabled: true,
            capability_categories: Vec::new(),
            tool_prefix: Some("github".to_string()),
            exposed_tools: vec!["repo_read".to_string()],
            default_allowlisted: true,
            approval_required: true,
            roots_enabled: false,
            trust_level: McpTrustLevel::Trusted,
            transport: McpTransportConfig::Stdio {
                command: "npx".to_string(),
                args: vec![
                    "-y".to_string(),
                    "@modelcontextprotocol/server-github".to_string(),
                ],
                cwd: None,
                env: Default::default(),
                timeout_ms: 2_000,
            },
        };

        let mut registry = ManagedMcpRegistry::load(&mut storage, std::slice::from_ref(&legacy))
            .expect("load registry");
        assert_eq!(registry.server_count(), 1);

        registry
            .remove_server(&mut storage, &legacy.id)
            .expect("remove managed record");
        assert_eq!(registry.server_count(), 0);
        assert!(registry.server(&legacy.id).is_none());

        let reopened = ManagedMcpRegistry::load(&mut storage, &[legacy]).expect("reload registry");
        assert_eq!(reopened.server_count(), 0);

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn load_backfills_missing_config_seed_capability_bindings_for_legacy_records() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system time")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("bernos-managed-mcp-backfill-{unique}"));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let db_path = dir.join("bernos.db");
        let mut storage = StorageService::open(&db_path).expect("open storage");

        let now_ms = crate::storage::current_timestamp_ms();
        let record = ManagedMcpServerRecord {
            server_id: "filesystem".to_string(),
            source_kind: ManagedMcpSourceKind::ConfigSeed,
            provider_id: None,
            package_ref: None,
            display_name: "Filesystem MCP".to_string(),
            description: None,
            transport: McpTransportConfig::Stdio {
                command: "npx".to_string(),
                args: vec![
                    "-y".to_string(),
                    "@modelcontextprotocol/server-filesystem".to_string(),
                ],
                cwd: None,
                env: Default::default(),
                timeout_ms: 2_000,
            },
            install_spec: None,
            env_requirements: Vec::new(),
            auth_requirements: Vec::new(),
            trust_policy: McpTrustLevel::Trusted,
            approval_policy: crate::mcp::registry::models::ManagedMcpApprovalPolicy::Direct,
            roots_policy: crate::mcp::registry::models::ManagedMcpRootsPolicy::Enabled,
            default_global_state: ManagedMcpGlobalState::GloballyEnabled,
            discovery_cache: None,
            discovery_status: crate::mcp::registry::models::ManagedMcpDiscoveryStatus::Unknown,
            last_test_result: None,
            capability_bindings: Vec::new(),
            tool_prefix: Some("fs".to_string()),
            exposed_tools: Vec::new(),
            default_allowlisted: true,
            removed: false,
            created_at_ms: now_ms,
            updated_at_ms: now_ms,
        };

        storage
            .upsert_managed_mcp_server(&crate::storage::StoredManagedMcpServerRecord {
                server_id: record.server_id.clone(),
                source_kind: record.source_kind.as_str().to_string(),
                provider_id: record.provider_id.clone(),
                package_ref: record.package_ref.clone(),
                display_name: record.display_name.clone(),
                default_global_state: record.default_global_state.as_str().to_string(),
                discovery_status: record.discovery_status.as_str().to_string(),
                record_json: serde_json::to_string(&record).expect("serialize record"),
                created_at_ms: record.created_at_ms,
                updated_at_ms: record.updated_at_ms,
            })
            .expect("store legacy record");

        let registry = ManagedMcpRegistry::load(&mut storage, &[]).expect("load registry");
        let loaded = registry.server("filesystem").expect("filesystem server");
        assert_eq!(loaded.capability_bindings.len(), 1);
        assert_eq!(
            loaded.capability_bindings[0].category,
            "filesystem_extension"
        );

        let reopened = ManagedMcpRegistry::load(&mut storage, &[]).expect("reload registry");
        let reopened_record = reopened.server("filesystem").expect("filesystem server");
        assert_eq!(reopened_record.capability_bindings.len(), 1);
        assert_eq!(
            reopened_record.capability_bindings[0].category,
            "filesystem_extension"
        );

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn import_registry_package_persists_normalized_managed_record() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system time")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("bernos-managed-mcp-import-{unique}"));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let db_path = dir.join("bernos.db");
        let mut storage = StorageService::open(&db_path).expect("open storage");
        let mut registry = ManagedMcpRegistry::load(&mut storage, &[]).expect("load registry");

        let record = registry
            .import_registry_package(
                &mut storage,
                &sample_package(),
                &ManagedMcpImportSpec::default(),
            )
            .expect("import package");

        assert_eq!(record.server_id, "acme-github-mcp");
        assert_eq!(record.source_kind.as_str(), "registry_import");
        assert_eq!(record.discovery_status.as_str(), "cached");
        assert_eq!(record.capability_bindings.len(), 2);

        let reloaded = ManagedMcpRegistry::load(&mut storage, &[]).expect("reload registry");
        assert_eq!(reloaded.server_count(), 1);

        let _ = std::fs::remove_dir_all(dir);
    }

    fn sample_package() -> McpCatalogServerPackage {
        McpCatalogServerPackage {
            provider_id: "official_registry_openapi".to_string(),
            package_id: "@acme/github-mcp".to_string(),
            canonical_source_url: "https://registry.example.test/acme/github-mcp".to_string(),
            display_name: "Acme GitHub MCP".to_string(),
            description: Some("Repo and issue access".to_string()),
            transport_kind: "stdio".to_string(),
            install_template: Some(McpCatalogInstallTemplate {
                transport: McpCatalogTransportTemplate {
                    kind: "stdio".to_string(),
                    command: Some("npx".to_string()),
                    args: vec!["@acme/github-mcp".to_string()],
                    cwd: None,
                    env: BTreeMap::new(),
                },
                readme_url: Some("https://example.test/readme".to_string()),
            }),
            env_requirements: vec![McpCatalogRequirementField {
                key: "GITHUB_TOKEN".to_string(),
                description: Some("GitHub PAT".to_string()),
                required: true,
            }],
            auth_requirements: Vec::new(),
            declared_tools: vec![McpCatalogToolSummary {
                name: "repo_read".to_string(),
                title: Some("Repo Read".to_string()),
                description: None,
            }],
            declared_resources: Vec::new(),
            declared_prompts: Vec::new(),
            recommended_capability_categories: vec![
                "repo-hosting".to_string(),
                "issues".to_string(),
            ],
        }
    }
}
