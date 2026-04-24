use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::mcp::registry::capabilities::normalize_capability_category;
use crate::mcp::registry::models::CapabilityBinding;
use crate::mcp::registry::ManagedMcpRegistry;
use crate::tool_registry::{ToolRegistry, ToolRegistryEntry};
use crate::tools::invocation::{normalize_tool_name, ToolCaller};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct SessionCapabilitySelection {
    #[serde(default)]
    pub(crate) categories: Vec<String>,
    #[serde(default = "initial_manifest_revision")]
    pub(crate) manifest_revision: u64,
}

impl Default for SessionCapabilitySelection {
    fn default() -> Self {
        Self {
            categories: Vec::new(),
            manifest_revision: initial_manifest_revision(),
        }
    }
}

impl SessionCapabilitySelection {
    pub(crate) fn new(categories: Vec<String>) -> Self {
        Self {
            categories,
            manifest_revision: initial_manifest_revision(),
        }
    }

    pub(crate) fn manifest_revision(&self) -> u64 {
        self.manifest_revision.max(initial_manifest_revision())
    }

    pub(crate) fn with_manifest_revision(mut self, revision: u64) -> Self {
        self.manifest_revision = revision.max(initial_manifest_revision());
        self
    }
}

pub(crate) fn normalize_session_capability_selection(
    requested_categories: Vec<String>,
    managed_registry: &ManagedMcpRegistry,
) -> Result<SessionCapabilitySelection, String> {
    let available_categories = available_session_capability_categories(managed_registry);
    let mut categories = Vec::new();

    for raw_category in requested_categories {
        let trimmed = raw_category.trim();
        if trimmed.is_empty() {
            continue;
        }
        let canonical = normalize_capability_category(trimmed)
            .ok_or_else(|| format!("unsupported capability category '{trimmed}'"))?;
        if !available_categories.contains(canonical) {
            return Err(format!(
                "capability category '{canonical}' is not currently available in the managed MCP runtime"
            ));
        }
        if !categories.iter().any(|category| category == canonical) {
            categories.push(canonical.to_string());
        }
    }

    Ok(SessionCapabilitySelection::new(categories))
}

fn initial_manifest_revision() -> u64 {
    1
}

pub(crate) fn compile_interactive_chat_allowed_tools(
    registry: &ToolRegistry,
    managed_registry: &ManagedMcpRegistry,
    selection: Option<&SessionCapabilitySelection>,
    additional_allowed_tools: Option<&[String]>,
) -> Result<Vec<String>, String> {
    let mut allowed_tools = if let Some(selection) = selection {
        let mut explicit = default_interactive_chat_tools(registry, true);
        explicit.extend(selected_mcp_tools_for_session(
            registry,
            managed_registry,
            selection,
        ));
        explicit
    } else {
        default_interactive_chat_tools(registry, false)
    };

    if let Some(additional_allowed_tools) = additional_allowed_tools {
        for tool_name in additional_allowed_tools {
            allowed_tools.push(normalize_tool_name(tool_name)?);
        }
    }

    allowed_tools.sort();
    allowed_tools.dedup();
    Ok(allowed_tools)
}

pub(crate) fn available_session_capability_categories(
    managed_registry: &ManagedMcpRegistry,
) -> BTreeSet<String> {
    let mut categories = BTreeSet::new();
    for server in managed_registry.servers() {
        if !server.is_globally_enabled() {
            continue;
        }
        for binding in &server.capability_bindings {
            categories.insert(binding.category.clone());
        }
    }
    categories
}

fn default_interactive_chat_tools(registry: &ToolRegistry, exclude_mcp: bool) -> Vec<String> {
    let mut names = registry
        .list()
        .into_iter()
        .filter(|entry| entry.descriptor.enabled)
        .filter(|entry| entry.descriptor.default_allowlisted)
        .filter(|entry| {
            entry
                .descriptor
                .allowed_callers
                .contains(&ToolCaller::AgentText)
        })
        .filter(|entry| {
            !exclude_mcp
                || entry
                    .descriptor
                    .interop
                    .as_ref()
                    .is_none_or(|interop| interop.provider != "mcp")
        })
        .map(|entry| entry.descriptor.name.clone())
        .collect::<Vec<_>>();
    names.sort();
    names.dedup();
    names
}

fn selected_mcp_tools_for_session(
    registry: &ToolRegistry,
    managed_registry: &ManagedMcpRegistry,
    selection: &SessionCapabilitySelection,
) -> Vec<String> {
    if selection.categories.is_empty() {
        return Vec::new();
    }

    let selected_categories = selection
        .categories
        .iter()
        .cloned()
        .collect::<BTreeSet<_>>();
    let mut bindings_by_server = BTreeMap::<String, Vec<&CapabilityBinding>>::new();
    for server in managed_registry.servers() {
        if !server.is_globally_enabled() {
            continue;
        }
        let matching = server
            .capability_bindings
            .iter()
            .filter(|binding| selected_categories.contains(&binding.category))
            .collect::<Vec<_>>();
        if !matching.is_empty() {
            bindings_by_server.insert(server.server_id.clone(), matching);
        }
    }

    let mut tool_names = Vec::new();
    for entry in registry.list() {
        let Some(interop) = entry.descriptor.interop.as_ref() else {
            continue;
        };
        if interop.provider != "mcp" || !entry.descriptor.enabled {
            continue;
        }
        if !entry
            .descriptor
            .allowed_callers
            .contains(&ToolCaller::AgentText)
        {
            continue;
        }
        let Some(bindings) = bindings_by_server.get(&interop.server_id) else {
            continue;
        };
        if bindings
            .iter()
            .any(|binding| binding_allows_tool(binding, entry, &interop.target_name))
        {
            tool_names.push(entry.descriptor.name.clone());
        }
    }

    tool_names.sort();
    tool_names.dedup();
    tool_names
}

fn binding_allows_tool(
    binding: &CapabilityBinding,
    entry: &ToolRegistryEntry,
    target_name: &str,
) -> bool {
    if binding.tool_subset.is_empty() {
        return true;
    }

    let descriptor_name = entry.descriptor.name.as_str();
    let normalized_target_name = normalize_tool_name(target_name).ok();
    binding.tool_subset.iter().any(|candidate| {
        normalize_tool_name(candidate)
            .ok()
            .is_some_and(|normalized| {
                normalized == descriptor_name
                    || normalized_target_name
                        .as_deref()
                        .is_some_and(|target| normalized == target)
            })
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use serde_json::json;

    use crate::config::{McpServerConfig, McpTransportConfig, McpTrustLevel};
    use crate::mcp::registry::models::CapabilityBinding;
    use crate::mcp::registry::ManagedMcpRegistry;
    use crate::storage::StorageService;
    use crate::tool_registry::{
        ToolBackendConfig, ToolBackendKind, ToolDescriptor, ToolInteropDescriptor,
        ToolInteropHints, ToolRegistry, ToolRegistryEntry, ToolSource,
    };
    use crate::tools::invocation::ToolCaller;

    use super::{
        available_session_capability_categories, compile_interactive_chat_allowed_tools,
        normalize_session_capability_selection, SessionCapabilitySelection,
    };

    #[test]
    fn available_categories_only_include_globally_enabled_servers() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system time")
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("bernos-session-capability-available-{unique}"));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let db_path = dir.join("bernos.db");
        let mut storage = StorageService::open(&db_path).expect("open storage");
        let mut registry = ManagedMcpRegistry::load(
            &mut storage,
            &[seed_server("github", true), seed_server("docs", false)],
        )
        .expect("load managed registry");
        registry
            .update_server(&mut storage, "github", |record| {
                record.capability_bindings = vec![CapabilityBinding {
                    category: "repository_hosting".to_string(),
                    preview_label: Some("Repository Hosting".to_string()),
                    tool_subset: Vec::new(),
                }];
                Ok(())
            })
            .expect("bind github capability");
        registry
            .update_server(&mut storage, "docs", |record| {
                record.capability_bindings = vec![CapabilityBinding {
                    category: "document_store".to_string(),
                    preview_label: Some("Document Store".to_string()),
                    tool_subset: Vec::new(),
                }];
                Ok(())
            })
            .expect("bind docs capability");

        let categories = available_session_capability_categories(&registry);

        assert!(categories.contains("repository_hosting"));
        assert!(!categories.contains("document_store"));

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn explicit_empty_selection_excludes_mcp_tools_from_interactive_chat_default() {
        let (managed_registry, tool_registry, dir) = managed_registry_and_tools();

        let allowed = compile_interactive_chat_allowed_tools(
            &tool_registry,
            &managed_registry,
            Some(&SessionCapabilitySelection::default()),
            None,
        )
        .expect("compile explicit session tools");

        assert!(!allowed.contains(&"github.repo_read".to_string()));
        assert!(allowed.contains(&"get_time".to_string()));

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn selected_categories_compile_to_matching_mcp_tools() {
        let (managed_registry, tool_registry, dir) = managed_registry_and_tools();
        let selection = normalize_session_capability_selection(
            vec!["repository_hosting".to_string()],
            &managed_registry,
        )
        .expect("normalize selection");

        let allowed = compile_interactive_chat_allowed_tools(
            &tool_registry,
            &managed_registry,
            Some(&selection),
            None,
        )
        .expect("compile selected tools");

        assert!(allowed.contains(&"github.repo_read".to_string()));
        assert!(!allowed.contains(&"docs.search".to_string()));

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn legacy_sessions_keep_default_allowlisted_mcp_tools() {
        let (managed_registry, tool_registry, dir) = managed_registry_and_tools();

        let allowed =
            compile_interactive_chat_allowed_tools(&tool_registry, &managed_registry, None, None)
                .expect("compile legacy tools");

        assert!(allowed.contains(&"github.repo_read".to_string()));

        let _ = std::fs::remove_dir_all(dir);
    }

    fn managed_registry_and_tools() -> (ManagedMcpRegistry, ToolRegistry, std::path::PathBuf) {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system time")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("bernos-session-capability-tools-{unique}"));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let db_path = dir.join("bernos.db");
        let mut storage = StorageService::open(&db_path).expect("open storage");
        let mut managed_registry = ManagedMcpRegistry::load(
            &mut storage,
            &[seed_server("github", true), seed_server("docs", true)],
        )
        .expect("load managed registry");
        managed_registry
            .update_server(&mut storage, "github", |record| {
                record.capability_bindings = vec![CapabilityBinding {
                    category: "repository_hosting".to_string(),
                    preview_label: Some("Repository Hosting".to_string()),
                    tool_subset: vec!["repo_read".to_string()],
                }];
                Ok(())
            })
            .expect("bind github capability");
        managed_registry
            .update_server(&mut storage, "docs", |record| {
                record.capability_bindings = vec![CapabilityBinding {
                    category: "document_store".to_string(),
                    preview_label: Some("Document Store".to_string()),
                    tool_subset: Vec::new(),
                }];
                Ok(())
            })
            .expect("bind docs capability");

        let mut tool_registry = ToolRegistry::with_builtins();
        register_mcp_tool(
            &mut tool_registry,
            "github.repo_read",
            "github",
            "repo_read",
        );
        register_mcp_tool(&mut tool_registry, "docs.search", "docs", "search");

        (managed_registry, tool_registry, dir)
    }

    fn seed_server(server_id: &str, enabled: bool) -> McpServerConfig {
        McpServerConfig {
            id: server_id.to_string(),
            label: Some(server_id.to_string()),
            enabled,
            capability_categories: Vec::new(),
            tool_prefix: Some(server_id.to_string()),
            exposed_tools: Vec::new(),
            default_allowlisted: true,
            approval_required: false,
            roots_enabled: false,
            trust_level: McpTrustLevel::Trusted,
            transport: McpTransportConfig::Stdio {
                command: "echo".to_string(),
                args: Vec::new(),
                cwd: None,
                env: BTreeMap::new(),
                timeout_ms: 1_000,
            },
        }
    }

    fn register_mcp_tool(
        registry: &mut ToolRegistry,
        name: &str,
        server_id: &str,
        target_name: &str,
    ) {
        registry
            .register(ToolRegistryEntry {
                descriptor: ToolDescriptor {
                    name: name.to_string(),
                    aliases: Vec::new(),
                    description: format!("Synthetic MCP tool {name}"),
                    input_schema: json!({"type":"object"}),
                    input_example: Some(json!({})),
                    output_schema: json!({"type":"object"}),
                    allowed_callers: vec![ToolCaller::AgentText],
                    backend_kind: ToolBackendKind::RemoteHttp,
                    capabilities: vec!["mcp".to_string()],
                    dangerous: false,
                    enabled: true,
                    default_allowlisted: true,
                    approval_required: false,
                    interop: Some(ToolInteropDescriptor {
                        provider: "mcp".to_string(),
                        server_id: server_id.to_string(),
                        server_label: Some(server_id.to_string()),
                        transport: "stdio".to_string(),
                        target_name: target_name.to_string(),
                        trust_level: "trusted".to_string(),
                        auth_mode: "none".to_string(),
                        default_allowlisted: true,
                        approval_required: false,
                        hints: ToolInteropHints::default(),
                    }),
                    source: ToolSource::Runtime,
                },
                backend: ToolBackendConfig::RemoteHttp {
                    url: format!("http://127.0.0.1/{name}"),
                    method: "POST".to_string(),
                    timeout_ms: 1_000,
                    headers: std::collections::HashMap::new(),
                },
            })
            .expect("register synthetic mcp tool");
    }
}
