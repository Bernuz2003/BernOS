use std::collections::BTreeMap;

use thiserror::Error;

use crate::config::{McpTransportConfig, McpTrustLevel};
use crate::mcp::catalog::models::McpCatalogServerPackage;
use crate::mcp::registry::capabilities::normalized_capability_bindings;
use crate::mcp::registry::models::{
    ManagedMcpApprovalPolicy, ManagedMcpDiscoveryStatus, ManagedMcpGlobalState,
    ManagedMcpRootsPolicy, ManagedMcpServerRecord, ManagedMcpSourceKind,
};
use crate::tools::invocation::normalize_tool_name;

#[derive(Debug, Clone, Default)]
pub(crate) struct ManagedMcpImportSpec {
    pub(crate) server_id: Option<String>,
    pub(crate) display_name: Option<String>,
    pub(crate) description: Option<String>,
    pub(crate) tool_prefix: Option<String>,
    pub(crate) exposed_tools: Vec<String>,
    pub(crate) default_allowlisted: bool,
    pub(crate) default_global_state: Option<ManagedMcpGlobalState>,
    pub(crate) trust_policy: Option<McpTrustLevel>,
    pub(crate) approval_policy: Option<ManagedMcpApprovalPolicy>,
    pub(crate) roots_policy: Option<ManagedMcpRootsPolicy>,
    pub(crate) capability_categories: Option<Vec<String>>,
    pub(crate) transport_env: BTreeMap<String, String>,
}

#[derive(Debug, Error)]
pub(crate) enum ManagedMcpImportError {
    #[error("managed MCP import requires an install template for package '{0}'")]
    MissingInstallTemplate(String),

    #[error("managed MCP import requires a stdio command for package '{0}'")]
    MissingStdioCommand(String),

    #[error("unsupported MCP transport '{transport}' for package '{package_id}'")]
    UnsupportedTransport {
        package_id: String,
        transport: String,
    },

    #[error("invalid managed MCP server id '{0}'")]
    InvalidServerId(String),

    #[error("{0}")]
    InvalidToolName(String),
}

pub(crate) fn build_registry_import_record(
    package: &McpCatalogServerPackage,
    spec: &ManagedMcpImportSpec,
    now_ms: i64,
) -> Result<ManagedMcpServerRecord, ManagedMcpImportError> {
    let server_id = normalize_managed_server_id(
        spec.server_id
            .as_deref()
            .or_else(|| Some(package.package_id.as_str()))
            .unwrap_or_default(),
    )?;
    let transport = catalog_transport_to_runtime(package, &spec.transport_env)?;
    let tool_prefix = spec
        .tool_prefix
        .as_deref()
        .map(normalize_tool_name)
        .transpose()
        .map_err(ManagedMcpImportError::InvalidToolName)?;
    let exposed_tools = normalize_tool_names(&spec.exposed_tools)?;

    let capability_bindings = spec
        .capability_categories
        .as_ref()
        .map(|categories| {
            normalized_capability_bindings(categories, Some(package.display_name.as_str()))
        })
        .filter(|bindings| !bindings.is_empty())
        .unwrap_or_else(|| {
            normalized_capability_bindings(
                &package.recommended_capability_categories,
                Some(package.display_name.as_str()),
            )
        });

    Ok(ManagedMcpServerRecord {
        server_id,
        source_kind: ManagedMcpSourceKind::RegistryImport,
        provider_id: Some(package.provider_id.clone()),
        package_ref: Some(package.package_id.clone()),
        display_name: spec
            .display_name
            .clone()
            .unwrap_or_else(|| package.display_name.clone()),
        description: spec
            .description
            .clone()
            .or_else(|| package.description.clone()),
        transport,
        install_spec: package.install_template.clone(),
        env_requirements: package.env_requirements.clone(),
        auth_requirements: package.auth_requirements.clone(),
        trust_policy: spec
            .trust_policy
            .clone()
            .unwrap_or(McpTrustLevel::Untrusted),
        approval_policy: spec
            .approval_policy
            .clone()
            .unwrap_or(ManagedMcpApprovalPolicy::Direct),
        roots_policy: spec
            .roots_policy
            .clone()
            .unwrap_or(ManagedMcpRootsPolicy::Enabled),
        default_global_state: spec
            .default_global_state
            .clone()
            .unwrap_or(ManagedMcpGlobalState::InstalledDisabled),
        discovery_cache: Some(package.clone()),
        discovery_status: ManagedMcpDiscoveryStatus::Cached,
        last_test_result: None,
        capability_bindings,
        tool_prefix,
        exposed_tools,
        default_allowlisted: spec.default_allowlisted,
        removed: false,
        created_at_ms: now_ms,
        updated_at_ms: now_ms,
    })
}

fn catalog_transport_to_runtime(
    package: &McpCatalogServerPackage,
    transport_env: &BTreeMap<String, String>,
) -> Result<McpTransportConfig, ManagedMcpImportError> {
    let install_template = package
        .install_template
        .as_ref()
        .ok_or_else(|| ManagedMcpImportError::MissingInstallTemplate(package.package_id.clone()))?;
    let transport = &install_template.transport;

    match transport.kind.trim().to_ascii_lowercase().as_str() {
        "stdio" => {
            let command = transport.command.clone().unwrap_or_default();
            if command.trim().is_empty() {
                return Err(ManagedMcpImportError::MissingStdioCommand(
                    package.package_id.clone(),
                ));
            }
            Ok(McpTransportConfig::Stdio {
                command,
                args: transport.args.clone(),
                cwd: transport.cwd.as_ref().map(Into::into),
                env: transport
                    .env
                    .clone()
                    .into_iter()
                    .chain(transport_env.clone())
                    .collect(),
                timeout_ms: 15_000,
            })
        }
        other => Err(ManagedMcpImportError::UnsupportedTransport {
            package_id: package.package_id.clone(),
            transport: other.to_string(),
        }),
    }
}

pub(crate) fn normalize_managed_server_id(raw: &str) -> Result<String, ManagedMcpImportError> {
    let mut slug = String::new();
    let mut last_was_sep = false;

    for ch in raw.trim().chars().flat_map(|ch| ch.to_lowercase()) {
        if ch.is_ascii_lowercase() || ch.is_ascii_digit() {
            slug.push(ch);
            last_was_sep = false;
            continue;
        }

        if matches!(ch, '-' | '_' | '.' | '/' | ':' | '@' | ' ' | '+') && !last_was_sep {
            slug.push('-');
            last_was_sep = true;
        }
    }

    let slug = slug.trim_matches('-').to_string();
    if slug.is_empty() {
        return Err(ManagedMcpImportError::InvalidServerId(raw.to_string()));
    }

    normalize_tool_name(&slug).map_err(|_| ManagedMcpImportError::InvalidServerId(raw.to_string()))
}

fn normalize_tool_names(raw: &[String]) -> Result<Vec<String>, ManagedMcpImportError> {
    let mut tools = Vec::new();
    for tool in raw {
        let normalized =
            normalize_tool_name(tool).map_err(ManagedMcpImportError::InvalidToolName)?;
        if !tools.contains(&normalized) {
            tools.push(normalized);
        }
    }
    Ok(tools)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use crate::mcp::catalog::models::{
        McpCatalogInstallTemplate, McpCatalogRequirementField, McpCatalogServerPackage,
        McpCatalogToolSummary, McpCatalogTransportTemplate,
    };
    use crate::mcp::registry::models::ManagedMcpGlobalState;

    use super::{build_registry_import_record, ManagedMcpImportError, ManagedMcpImportSpec};

    #[test]
    fn builds_disabled_registry_import_record_with_normalized_categories() {
        let package = sample_package();
        let record = build_registry_import_record(&package, &ManagedMcpImportSpec::default(), 42)
            .expect("build import record");

        assert_eq!(record.server_id, "acme-github-mcp");
        assert_eq!(record.source_kind.as_str(), "registry_import");
        assert_eq!(
            record.default_global_state,
            ManagedMcpGlobalState::InstalledDisabled
        );
        assert_eq!(record.discovery_status.as_str(), "cached");
        assert_eq!(record.capability_bindings.len(), 2);
        assert_eq!(record.capability_bindings[0].category, "repository_hosting");
        assert_eq!(record.capability_bindings[1].category, "issue_tracker");
        assert!(record.discovery_cache.is_some());
    }

    #[test]
    fn rejects_catalog_packages_without_stdio_command() {
        let mut package = sample_package();
        package.install_template = Some(McpCatalogInstallTemplate {
            transport: McpCatalogTransportTemplate {
                kind: "stdio".to_string(),
                command: None,
                args: Vec::new(),
                cwd: None,
                env: BTreeMap::new(),
            },
            readme_url: None,
        });

        let error = build_registry_import_record(&package, &ManagedMcpImportSpec::default(), 42)
            .unwrap_err();
        assert!(matches!(
            error,
            ManagedMcpImportError::MissingStdioCommand(_)
        ));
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
