use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::mcp::registry::models::{CapabilityBinding, ManagedMcpServerRecord};
use crate::mcp::registry::ManagedMcpRegistry;
use crate::runtime::actions::builtin_action_descriptors;
use crate::session::{requestable_session_capability_categories, SessionCapabilitySelection};
use crate::tool_registry::{ToolBackendKind, ToolRegistry, ToolSource};
use crate::tools::invocation::{normalize_tool_name, ToolCaller};

const INITIAL_MANIFEST_REVISION: u64 = 1;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub(crate) struct AgentCapabilityManifest {
    pub(crate) manifest_revision: u64,
    pub(crate) caller: ToolCaller,
    pub(crate) tool_syntax: String,
    pub(crate) action_syntax: String,
    pub(crate) request_capability_syntax: String,
    pub(crate) tools: Vec<AgentToolManifestEntry>,
    pub(crate) actions: Vec<AgentActionManifestEntry>,
    pub(crate) boundary_restrictions: Vec<String>,
    pub(crate) requestable_capabilities: Vec<AgentRequestableCapabilityEntry>,
    pub(crate) active_capability_bindings: Vec<AgentActiveCapabilityBinding>,
    pub(crate) active_orchestration_assists: Vec<String>,
    pub(crate) remote_content_artifacts: Vec<String>,
    pub(crate) capability_constraints: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub(crate) struct AgentToolManifestEntry {
    pub(crate) name: String,
    pub(crate) description: String,
    pub(crate) input_schema: Value,
    pub(crate) input_example: Value,
    pub(crate) dangerous: bool,
    pub(crate) backend_kind: ToolBackendKind,
    pub(crate) source: ToolSource,
    pub(crate) capabilities: Vec<String>,
    pub(crate) notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub(crate) struct AgentActionManifestEntry {
    pub(crate) name: String,
    pub(crate) description: String,
    pub(crate) input_schema: Value,
    pub(crate) input_example: Value,
    pub(crate) notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct AgentRequestableCapabilityEntry {
    pub(crate) category: String,
    pub(crate) candidate_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct AgentActiveCapabilityBinding {
    pub(crate) category: String,
    pub(crate) server_id: String,
    pub(crate) server_label: String,
    pub(crate) preview_label: Option<String>,
    pub(crate) active_tool_count: usize,
}

pub(crate) struct AgentCapabilityManifestBuildContext<'a> {
    registry: &'a ToolRegistry,
    caller: ToolCaller,
    allowed_tools: Option<&'a [String]>,
    actions_allowed: Option<bool>,
    managed_mcp_registry: Option<&'a ManagedMcpRegistry>,
    session_capability_selection: Option<&'a SessionCapabilitySelection>,
    manifest_revision: Option<u64>,
    boundary_restrictions: Vec<String>,
    active_orchestration_assists: Vec<String>,
    remote_content_artifacts: Vec<String>,
    capability_constraints: Vec<String>,
}

impl<'a> AgentCapabilityManifestBuildContext<'a> {
    pub(crate) fn new(registry: &'a ToolRegistry, caller: ToolCaller) -> Self {
        Self {
            registry,
            caller,
            allowed_tools: None,
            actions_allowed: None,
            managed_mcp_registry: None,
            session_capability_selection: None,
            manifest_revision: None,
            boundary_restrictions: Vec::new(),
            active_orchestration_assists: Vec::new(),
            remote_content_artifacts: Vec::new(),
            capability_constraints: Vec::new(),
        }
    }

    pub(crate) fn with_allowed_tools(mut self, allowed_tools: Option<&'a [String]>) -> Self {
        self.allowed_tools = allowed_tools;
        self
    }

    pub(crate) fn with_actions_allowed(mut self, actions_allowed: bool) -> Self {
        self.actions_allowed = Some(actions_allowed);
        self
    }

    pub(crate) fn with_session_capabilities(
        mut self,
        managed_mcp_registry: &'a ManagedMcpRegistry,
        selection: Option<&'a SessionCapabilitySelection>,
    ) -> Self {
        self.managed_mcp_registry = Some(managed_mcp_registry);
        self.session_capability_selection = selection;
        self
    }

    pub(crate) fn with_boundary_restrictions(mut self, boundary_restrictions: Vec<String>) -> Self {
        self.boundary_restrictions = boundary_restrictions;
        self
    }
}

pub(crate) fn build_agent_capability_manifest_with_allowlist(
    registry: &ToolRegistry,
    caller: ToolCaller,
    allowed_tools: Option<&[String]>,
) -> AgentCapabilityManifest {
    build_agent_capability_manifest(
        AgentCapabilityManifestBuildContext::new(registry, caller)
            .with_allowed_tools(allowed_tools),
    )
}

pub(crate) fn build_agent_capability_manifest(
    context: AgentCapabilityManifestBuildContext<'_>,
) -> AgentCapabilityManifest {
    let tools = context
        .registry
        .list()
        .into_iter()
        .filter(|entry| entry.descriptor.enabled)
        .filter(|entry| entry.descriptor.allowed_callers.contains(&context.caller))
        .filter(|entry| match context.allowed_tools {
            Some(allowlist) => allowlist
                .iter()
                .any(|tool_name| tool_name == &entry.descriptor.name),
            None => entry.descriptor.default_allowlisted,
        })
        .map(|entry| AgentToolManifestEntry {
            name: entry.descriptor.name.clone(),
            description: entry.descriptor.description.clone(),
            input_schema: entry.descriptor.input_schema.clone(),
            input_example: entry
                .descriptor
                .input_example
                .clone()
                .unwrap_or_else(|| synthesize_object_example(&entry.descriptor.input_schema)),
            dangerous: entry.descriptor.dangerous,
            backend_kind: entry.descriptor.backend_kind.clone(),
            source: entry.descriptor.source.clone(),
            capabilities: entry.descriptor.capabilities.clone(),
            notes: build_tool_notes(entry.descriptor.dangerous, &entry.descriptor.capabilities),
        })
        .collect();

    let actions_allowed = context
        .actions_allowed
        .unwrap_or_else(|| context.caller.can_orchestrate_actions())
        && context.caller.can_orchestrate_actions();
    let actions = if actions_allowed {
        builtin_action_descriptors()
            .into_iter()
            .map(|descriptor| AgentActionManifestEntry {
                name: descriptor.name,
                description: descriptor.description,
                input_schema: descriptor.input_schema.clone(),
                input_example: descriptor.input_example,
                notes: descriptor.notes,
            })
            .collect()
    } else {
        Vec::new()
    };
    let requestable_capabilities = requestable_capability_entries(
        context.managed_mcp_registry,
        context.session_capability_selection,
    );
    let active_capability_bindings = active_capability_bindings(
        context.registry,
        context.allowed_tools,
        context.managed_mcp_registry,
        context.session_capability_selection,
    );
    let manifest_revision = context
        .manifest_revision
        .or_else(|| {
            context
                .session_capability_selection
                .map(SessionCapabilitySelection::manifest_revision)
        })
        .unwrap_or(INITIAL_MANIFEST_REVISION)
        .max(INITIAL_MANIFEST_REVISION);

    AgentCapabilityManifest {
        manifest_revision,
        caller: context.caller,
        tool_syntax: "TOOL:<name> <json-object>".to_string(),
        action_syntax: "ACTION:<name> <json-object>".to_string(),
        request_capability_syntax:
            r#"TOOL:request_capability {"capability":"<category>","reason":"<why it is needed>"}"#
                .to_string(),
        tools,
        actions,
        boundary_restrictions: context.boundary_restrictions,
        requestable_capabilities,
        active_capability_bindings,
        active_orchestration_assists: context.active_orchestration_assists,
        remote_content_artifacts: context.remote_content_artifacts,
        capability_constraints: context.capability_constraints,
    }
}

fn requestable_capability_entries(
    managed_mcp_registry: Option<&ManagedMcpRegistry>,
    selection: Option<&SessionCapabilitySelection>,
) -> Vec<AgentRequestableCapabilityEntry> {
    let Some(managed_mcp_registry) = managed_mcp_registry else {
        return Vec::new();
    };

    requestable_session_capability_categories(managed_mcp_registry, selection)
        .into_iter()
        .map(|category| AgentRequestableCapabilityEntry {
            candidate_count: candidate_count_for_category(managed_mcp_registry, &category),
            category,
        })
        .collect()
}

fn candidate_count_for_category(
    managed_mcp_registry: &ManagedMcpRegistry,
    category: &str,
) -> usize {
    managed_mcp_registry
        .servers()
        .filter(|server| server.is_globally_enabled())
        .filter(|server| {
            server
                .capability_bindings
                .iter()
                .any(|binding| binding.category == category)
        })
        .count()
}

fn active_capability_bindings(
    registry: &ToolRegistry,
    allowed_tools: Option<&[String]>,
    managed_mcp_registry: Option<&ManagedMcpRegistry>,
    selection: Option<&SessionCapabilitySelection>,
) -> Vec<AgentActiveCapabilityBinding> {
    let (Some(managed_mcp_registry), Some(selection)) = (managed_mcp_registry, selection) else {
        return Vec::new();
    };
    if selection.categories.is_empty() {
        return Vec::new();
    }

    let selected_categories = selection.categories.iter().collect::<BTreeSet<_>>();
    let mut bindings = managed_mcp_registry
        .servers()
        .filter(|server| server.is_globally_enabled())
        .flat_map(|server| {
            server
                .capability_bindings
                .iter()
                .filter(|binding| selected_categories.contains(&binding.category))
                .map(|binding| AgentActiveCapabilityBinding {
                    category: binding.category.clone(),
                    server_id: server.server_id.clone(),
                    server_label: server.display_name.clone(),
                    preview_label: binding.preview_label.clone(),
                    active_tool_count: active_tool_count_for_binding(
                        registry,
                        allowed_tools,
                        server,
                        binding,
                    ),
                })
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();

    bindings.sort_by(|left, right| {
        (
            left.category.as_str(),
            left.server_label.as_str(),
            left.server_id.as_str(),
        )
            .cmp(&(
                right.category.as_str(),
                right.server_label.as_str(),
                right.server_id.as_str(),
            ))
    });
    bindings.dedup_by(|left, right| {
        left.category == right.category && left.server_id == right.server_id
    });
    bindings
}

fn active_tool_count_for_binding(
    registry: &ToolRegistry,
    allowed_tools: Option<&[String]>,
    server: &ManagedMcpServerRecord,
    binding: &CapabilityBinding,
) -> usize {
    registry
        .list()
        .into_iter()
        .filter(|entry| entry.descriptor.enabled)
        .filter(|entry| {
            allowed_tools
                .map(|allowlist| {
                    allowlist
                        .iter()
                        .any(|tool_name| tool_name == &entry.descriptor.name)
                })
                .unwrap_or(entry.descriptor.default_allowlisted)
        })
        .filter(|entry| {
            let Some(interop) = entry.descriptor.interop.as_ref() else {
                return false;
            };
            interop.provider == "mcp"
                && interop.server_id == server.server_id
                && binding_allows_tool(binding, &entry.descriptor.name, &interop.target_name)
        })
        .count()
}

fn binding_allows_tool(
    binding: &CapabilityBinding,
    descriptor_name: &str,
    target_name: &str,
) -> bool {
    if binding.tool_subset.is_empty() {
        return true;
    }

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

fn build_tool_notes(dangerous: bool, capabilities: &[String]) -> Vec<String> {
    let mut notes = Vec::new();
    if dangerous {
        notes.push("Dangerous: this operation can execute code or mutate workspace state.".into());
    }
    if !capabilities.is_empty() {
        notes.push(format!("Capabilities: {}.", capabilities.join(", ")));
    }
    notes
}

fn synthesize_object_example(schema: &Value) -> Value {
    let Some(properties) = schema.get("properties").and_then(Value::as_object) else {
        return json!({});
    };

    let required = schema
        .get("required")
        .and_then(Value::as_array)
        .map(|items| items.iter().filter_map(Value::as_str).collect::<Vec<_>>())
        .unwrap_or_default();

    let mut example = Map::new();
    if required.is_empty() {
        return Value::Object(example);
    }

    for field in required {
        let Some(field_schema) = properties.get(field) else {
            continue;
        };
        example.insert(field.to_string(), synthesize_value(field_schema));
    }

    Value::Object(example)
}

fn synthesize_value(schema: &Value) -> Value {
    match schema.get("type").and_then(Value::as_str) {
        Some("string") => Value::String("string".to_string()),
        Some("integer") => json!(0),
        Some("number") => json!(0),
        Some("boolean") => json!(false),
        Some("array") => Value::Array(Vec::new()),
        Some("object") => synthesize_object_example(schema),
        _ => Value::Null,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::build_agent_capability_manifest_with_allowlist;
    use crate::tool_registry::{
        HostExecutor, ToolBackendConfig, ToolBackendKind, ToolDescriptor, ToolRegistry,
        ToolRegistryEntry, ToolSource,
    };
    use crate::tools::invocation::ToolCaller;

    #[test]
    fn filters_disabled_and_disallowed_tools_from_manifest() {
        let mut registry = ToolRegistry::new();
        registry
            .register(ToolRegistryEntry {
                descriptor: ToolDescriptor {
                    name: "visible_tool".to_string(),
                    aliases: vec![],
                    description: "visible".to_string(),
                    input_schema: json!({
                        "type": "object",
                        "required": ["path"],
                        "properties": {"path": {"type": "string"}},
                        "additionalProperties": false
                    }),
                    input_example: None,
                    output_schema: json!({"type": "object"}),
                    allowed_callers: vec![ToolCaller::AgentText],
                    backend_kind: ToolBackendKind::Host,
                    capabilities: vec!["fs".to_string()],
                    dangerous: false,
                    enabled: true,
                    default_allowlisted: true,
                    approval_required: false,
                    interop: None,
                    source: ToolSource::BuiltIn,
                },
                backend: ToolBackendConfig::Host {
                    executor: HostExecutor::Dynamic("read_file".to_string()),
                },
            })
            .expect("register visible tool");
        registry
            .register(ToolRegistryEntry {
                descriptor: ToolDescriptor {
                    name: "hidden_tool".to_string(),
                    aliases: vec![],
                    description: "hidden".to_string(),
                    input_schema: json!({"type": "object", "properties": {}, "additionalProperties": false}),
                    input_example: None,
                    output_schema: json!({"type": "object"}),
                    allowed_callers: vec![ToolCaller::Programmatic],
                    backend_kind: ToolBackendKind::Host,
                    capabilities: vec![],
                    dangerous: false,
                    enabled: true,
                    default_allowlisted: true,
                    approval_required: false,
                    interop: None,
                    source: ToolSource::BuiltIn,
                },
                backend: ToolBackendConfig::Host {
                    executor: HostExecutor::Dynamic("list_files".to_string()),
                },
            })
            .expect("register hidden tool");
        registry
            .register(ToolRegistryEntry {
                descriptor: ToolDescriptor {
                    name: "disabled_tool".to_string(),
                    aliases: vec![],
                    description: "disabled".to_string(),
                    input_schema: json!({"type": "object", "properties": {}, "additionalProperties": false}),
                    input_example: None,
                    output_schema: json!({"type": "object"}),
                    allowed_callers: vec![ToolCaller::AgentText],
                    backend_kind: ToolBackendKind::Host,
                    capabilities: vec![],
                    dangerous: false,
                    enabled: false,
                    default_allowlisted: true,
                    approval_required: false,
                    interop: None,
                    source: ToolSource::BuiltIn,
                },
                backend: ToolBackendConfig::Host {
                    executor: HostExecutor::Dynamic("list_files".to_string()),
                },
            })
            .expect("register disabled tool");

        let manifest =
            build_agent_capability_manifest_with_allowlist(&registry, ToolCaller::AgentText, None);
        let tool_names: Vec<&str> = manifest
            .tools
            .iter()
            .map(|tool| tool.name.as_str())
            .collect();

        assert_eq!(tool_names, vec!["visible_tool"]);
        assert_eq!(manifest.tools[0].input_example, json!({"path": "string"}));
    }

    #[test]
    fn exposes_actions_only_to_agent_text_callers() {
        let registry = ToolRegistry::with_builtins();

        let agent_text_manifest =
            build_agent_capability_manifest_with_allowlist(&registry, ToolCaller::AgentText, None);
        let supervisor_manifest = build_agent_capability_manifest_with_allowlist(
            &registry,
            ToolCaller::AgentSupervisor,
            None,
        );
        let programmatic_manifest = build_agent_capability_manifest_with_allowlist(
            &registry,
            ToolCaller::Programmatic,
            None,
        );

        assert!(agent_text_manifest.actions.is_empty());
        assert_eq!(supervisor_manifest.actions.len(), 4);
        assert!(programmatic_manifest.actions.is_empty());
    }
}
