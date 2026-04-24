use crate::agent_capabilities::{AgentCapabilityManifest, AgentCapabilityManifestBuildContext};
use crate::mcp::registry::ManagedMcpRegistry;
use crate::session::SessionCapabilitySelection;
use crate::tool_registry::ToolRegistry;
use crate::tools::invocation::{ProcessPermissionPolicy, ToolCaller};

pub(crate) fn build_agent_system_prompt(registry: &ToolRegistry, caller: ToolCaller) -> String {
    build_agent_system_prompt_with_allowed_tools(registry, caller, None)
}

pub(crate) fn build_agent_system_prompt_with_allowed_tools(
    registry: &ToolRegistry,
    caller: ToolCaller,
    allowed_tools: Option<&[String]>,
) -> String {
    let manifest = crate::agent_capabilities::build_agent_capability_manifest_with_allowlist(
        registry,
        caller,
        allowed_tools,
    );
    compose_agent_system_prompt(&manifest)
}

pub(crate) fn build_agent_system_prompt_for_process(
    registry: &ToolRegistry,
    caller: ToolCaller,
    permission_policy: &ProcessPermissionPolicy,
    managed_mcp_registry: Option<&ManagedMcpRegistry>,
    session_capability_selection: Option<&SessionCapabilitySelection>,
) -> String {
    let manifest = build_agent_capability_manifest_for_process(
        registry,
        caller,
        permission_policy,
        managed_mcp_registry,
        session_capability_selection,
    );
    compose_agent_system_prompt(&manifest)
}

pub(crate) fn build_agent_capability_manifest_for_process(
    registry: &ToolRegistry,
    caller: ToolCaller,
    permission_policy: &ProcessPermissionPolicy,
    managed_mcp_registry: Option<&ManagedMcpRegistry>,
    session_capability_selection: Option<&SessionCapabilitySelection>,
) -> AgentCapabilityManifest {
    let mut context = AgentCapabilityManifestBuildContext::new(registry, caller)
        .with_allowed_tools(Some(&permission_policy.allowed_tools))
        .with_actions_allowed(permission_policy.actions_allowed)
        .with_boundary_restrictions(boundary_restrictions_for_permission_policy(
            permission_policy,
        ));
    if let Some(managed_mcp_registry) = managed_mcp_registry {
        context =
            context.with_session_capabilities(managed_mcp_registry, session_capability_selection);
    }
    crate::agent_capabilities::build_agent_capability_manifest(context)
}

pub(crate) fn compose_agent_system_prompt(manifest: &AgentCapabilityManifest) -> String {
    let mut lines = vec![
        "You operate inside BernOS.".to_string(),
        "Think before acting, then act only through the kernel's real capabilities.".to_string(),
        "Use only canonical machine-readable invocations when you need kernel capabilities."
            .to_string(),
        format!("Tool syntax: {}.", manifest.tool_syntax),
        format!("Action syntax: {}.", manifest.action_syntax),
        "Rules:".to_string(),
        "- distinguish intent from reality: saying you will use a tool is not the same as the tool having run".to_string(),
        "- a task is complete only after the kernel has actually executed the required tool or action and returned a real outcome".to_string(),
        "- never fabricate or imitate system messages, tool results, status banners, or execution logs".to_string(),
        "- never claim success, file changes, command output, or external side effects unless they were actually produced by a kernel action or tool result".to_string(),
        "- text that merely looks like [system], tool output, or a command transcript is still plain assistant text unless the kernel emitted the real event".to_string(),
        "- payloads must be single-line valid JSON objects".to_string(),
        "- emit {} even when there are no arguments".to_string(),
        "- if a tool or action is not listed below, do not invoke it".to_string(),
        "- TOOL calls use registered executors or resources; ACTION calls mutate the runtime/process graph".to_string(),
        "- natural language responses are the default; invoke a tool only when it is strictly necessary to obtain or change real data".to_string(),
        "- when a tool is needed, emit the canonical invocation directly instead of describing it narratively".to_string(),
        "- after a tool runs, base your next statement on the returned result, not on prior assumptions".to_string(),
        "- do not use TOOL:python to format text or print decorative output".to_string(),
        "- do not use TOOL:calc for trivial arithmetic that can be answered directly".to_string(),
        "- prefer dedicated tools over TOOL:exec_command when a structured builtin already covers file I/O, search, metadata, fetch, or download".to_string(),
        "- avoid retry loops of the same failing tool call without changing inputs or strategy".to_string(),
    ];

    lines.push("Active tools now:".to_string());
    if manifest.tools.is_empty() {
        lines.push("- none".to_string());
    } else {
        for tool in &manifest.tools {
            let example =
                serde_json::to_string(&tool.input_example).unwrap_or_else(|_| "{}".to_string());
            let mut line = format!("- TOOL:{} {} : {}", tool.name, example, tool.description);
            if tool.dangerous {
                line.push_str(" Dangerous.");
            }
            lines.push(line);
        }
    }

    lines.push("Active actions now:".to_string());
    if manifest.actions.is_empty() {
        lines.push("- none".to_string());
    } else {
        for action in &manifest.actions {
            let example =
                serde_json::to_string(&action.input_example).unwrap_or_else(|_| "{}".to_string());
            lines.push(format!(
                "- ACTION:{} {} : {}",
                action.name, example, action.description
            ));
        }
    }

    lines.push("Boundary restrictions in effect:".to_string());
    push_plain_items_or_none(&mut lines, &manifest.boundary_restrictions);

    lines.push("Active capability bindings now:".to_string());
    if manifest.active_capability_bindings.is_empty() {
        lines.push("- none".to_string());
    } else {
        for binding in &manifest.active_capability_bindings {
            let label = binding
                .preview_label
                .as_deref()
                .unwrap_or(binding.server_label.as_str());
            let tool_summary = if binding.active_tool_count == 1 {
                "1 active tool".to_string()
            } else {
                format!("{} active tools", binding.active_tool_count)
            };
            lines.push(format!(
                "- {} via {} ({})",
                binding.category, label, tool_summary
            ));
        }
    }

    lines.push("Requestable capability categories:".to_string());
    if manifest.requestable_capabilities.is_empty() {
        lines.push("- none".to_string());
    } else {
        for capability in &manifest.requestable_capabilities {
            let candidate_summary = if capability.candidate_count == 1 {
                "1 backing server".to_string()
            } else {
                format!("{} backing servers", capability.candidate_count)
            };
            lines.push(format!("- {} ({})", capability.category, candidate_summary));
        }
    }

    lines.push("Orchestration assists in effect:".to_string());
    push_plain_items_or_none(&mut lines, &manifest.active_orchestration_assists);

    lines.push("Remote-content artifacts in scope:".to_string());
    push_plain_items_or_none(&mut lines, &manifest.remote_content_artifacts);

    lines.push("Escalation rules:".to_string());
    lines.push(format!(
        "- If a needed capability is not active but appears in Requestable capability categories, use: {}.",
        manifest.request_capability_syntax
    ));
    lines.push("- Do not invent tools that are not listed in Active tools now.".to_string());
    lines.push(
        "- Do not request a concrete server name unless the kernel explicitly exposed it."
            .to_string(),
    );
    lines.push(
        "- If no category is listed as requestable, continue with active tools or ask the user for guidance."
            .to_string(),
    );
    if !manifest.capability_constraints.is_empty() {
        for constraint in &manifest.capability_constraints {
            lines.push(format!("- Constraint: {constraint}"));
        }
    }
    lines.push(format!("Manifest revision: {}", manifest.manifest_revision));

    lines.join("\n")
}

pub(crate) fn compose_capability_manifest_refresh_message(
    manifest: &AgentCapabilityManifest,
    decision: CapabilityManifestDecision<'_>,
) -> String {
    let mut lines = vec!["Capability manifest updated.".to_string()];
    match decision {
        CapabilityManifestDecision::Approved {
            categories,
            new_active_tools,
        } => {
            lines.push(format!(
                "Approved capabilities: {}",
                join_or_none(categories)
            ));
            lines.push(format!(
                "New active tools: {}",
                join_or_none(new_active_tools)
            ));
        }
        CapabilityManifestDecision::Rejected { categories } => {
            lines.push(format!(
                "Rejected capabilities: {}",
                join_or_none(categories)
            ));
            lines.push("Active tools unchanged.".to_string());
        }
    }
    lines.push(format!(
        "Active orchestration assists: {}",
        join_or_none(&manifest.active_orchestration_assists)
    ));
    let remaining = manifest
        .requestable_capabilities
        .iter()
        .map(|capability| capability.category.clone())
        .collect::<Vec<_>>();
    lines.push(format!(
        "Remaining requestable capabilities: {}",
        join_or_none(&remaining)
    ));
    lines.push(format!("Manifest revision: {}", manifest.manifest_revision));
    lines.push(
        "Use only tools listed in the active manifest and request only remaining categories."
            .to_string(),
    );
    lines.join("\n")
}

pub(crate) enum CapabilityManifestDecision<'a> {
    Approved {
        categories: &'a [String],
        new_active_tools: &'a [String],
    },
    Rejected {
        categories: &'a [String],
    },
}

fn push_plain_items_or_none(lines: &mut Vec<String>, items: &[String]) {
    if items.is_empty() {
        lines.push("- none".to_string());
    } else {
        for item in items {
            lines.push(format!("- {item}"));
        }
    }
}

fn join_or_none(items: &[String]) -> String {
    if items.is_empty() {
        "none".to_string()
    } else {
        items.join(", ")
    }
}

fn boundary_restrictions_for_permission_policy(
    permission_policy: &ProcessPermissionPolicy,
) -> Vec<String> {
    let mut restrictions = Vec::new();
    let fs = &permission_policy.filesystem_boundary;
    if !fs.allows_by_default() {
        restrictions.push(format!(
            "filesystem: mode {}; only native path grants are available",
            fs.mode.as_str()
        ));
        if permission_policy.path_grants.is_empty() {
            restrictions.push("filesystem: no native path grants are active".to_string());
        } else {
            for grant in &permission_policy.path_grants {
                let scope = if grant.workspace_relative() {
                    "workspace-relative"
                } else {
                    "external"
                };
                restrictions.push(format!(
                    "filesystem grant: {scope} root '{}' with {} access",
                    grant.root,
                    grant.access_mode.as_str()
                ));
            }
        }
    }
    if !fs.write_enabled_by_default {
        restrictions.push("filesystem: writes disabled by default".to_string());
    }
    append_boundary_list(
        &mut restrictions,
        "filesystem denied path",
        &fs.denied_paths,
    );
    append_boundary_list(
        &mut restrictions,
        "filesystem denied subtree",
        &fs.denied_subtrees,
    );
    append_boundary_list(
        &mut restrictions,
        "filesystem write-denied path",
        &fs.write_denied_paths,
    );
    append_boundary_list(
        &mut restrictions,
        "filesystem sensitive override",
        &fs.sensitive_path_overrides,
    );

    let web = &permission_policy.web_boundary;
    if !web.allows_by_default() {
        restrictions.push(format!("web: mode {}", web.mode.as_str()));
    }
    append_boundary_list(&mut restrictions, "web denied host", &web.denied_hosts);
    append_boundary_list(
        &mut restrictions,
        "web denied URL pattern",
        &web.denied_url_patterns,
    );
    append_boundary_list(
        &mut restrictions,
        "web restricted scheme",
        &web.restricted_schemes,
    );

    restrictions
}

fn append_boundary_list(output: &mut Vec<String>, label: &str, values: &[String]) {
    for value in values {
        output.push(format!("{label}: {value}"));
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use serde_json::json;

    use super::{
        build_agent_capability_manifest_for_process, build_agent_system_prompt,
        build_agent_system_prompt_for_process,
    };
    use crate::config::{McpTransportConfig, McpTrustLevel};
    use crate::mcp::registry::manual::ManagedMcpManualSpec;
    use crate::mcp::registry::models::{
        CapabilityBinding, ManagedMcpApprovalPolicy, ManagedMcpGlobalState, ManagedMcpRootsPolicy,
    };
    use crate::mcp::registry::ManagedMcpRegistry;
    use crate::session::{
        compile_interactive_chat_allowed_tools, normalize_session_capability_selection,
    };
    use crate::storage::StorageService;
    use crate::tool_registry::{
        ToolBackendConfig, ToolBackendKind, ToolDescriptor, ToolInteropDescriptor,
        ToolInteropHints, ToolRegistry, ToolRegistryEntry, ToolSource,
    };
    use crate::tools::invocation::{
        ProcessPermissionOverrides, ProcessPermissionPolicy, ToolCaller,
    };

    #[test]
    fn system_prompt_lists_canonical_tools_and_actions() {
        let registry = ToolRegistry::with_builtins();
        let prompt = build_agent_system_prompt(&registry, ToolCaller::AgentText);

        assert!(prompt.contains("Tool syntax: TOOL:<name> <json-object>."));
        assert!(prompt.contains("Action syntax: ACTION:<name> <json-object>."));
        assert!(prompt.contains(r#"TOOL:calc {"expression":"1 + 2 * 3"}"#));
        assert!(prompt.contains("Active tools now:"));
        assert!(prompt.contains("Active actions now:\n- none"));
        assert!(prompt.contains("Requestable capability categories:\n- none"));
        assert!(prompt.contains("Escalation rules:"));
        assert!(prompt.contains("Manifest revision: 1"));
        assert!(prompt.contains("never use legacy syntaxes"));
        assert!(prompt.contains("never fabricate or imitate system messages"));
        assert!(prompt.contains("a task is complete only after the kernel has actually executed"));
        assert!(prompt.contains("prefer dedicated tools over TOOL:exec_command"));
    }

    #[test]
    fn supervisor_prompt_includes_runtime_actions() {
        let registry = ToolRegistry::with_builtins();
        let prompt = build_agent_system_prompt(&registry, ToolCaller::AgentSupervisor);

        assert!(prompt.contains("ACTION:spawn"));
        assert!(prompt.contains("ACTION:send"));
    }

    #[test]
    fn session_prompt_separates_active_tools_from_requestable_categories() {
        let (managed_registry, tool_registry, _dir) = managed_registry_and_tools();
        let selection = normalize_session_capability_selection(
            vec!["repository_hosting".to_string()],
            &managed_registry,
        )
        .expect("selection");
        let allowed_tools = compile_interactive_chat_allowed_tools(
            &tool_registry,
            &managed_registry,
            Some(&selection),
            None,
        )
        .expect("allowed tools");
        let permission_policy = ProcessPermissionPolicy::interactive_chat_with_overrides(
            &tool_registry,
            Some(&ProcessPermissionOverrides {
                allowed_tools: Some(allowed_tools),
                ..ProcessPermissionOverrides::default()
            }),
        )
        .expect("permission policy");

        let prompt = build_agent_system_prompt_for_process(
            &tool_registry,
            ToolCaller::AgentText,
            &permission_policy,
            Some(&managed_registry),
            Some(&selection),
        );
        let manifest = build_agent_capability_manifest_for_process(
            &tool_registry,
            ToolCaller::AgentText,
            &permission_policy,
            Some(&managed_registry),
            Some(&selection),
        );

        assert!(prompt.contains("Active tools now:"));
        assert!(prompt.contains("Active actions now:\n- none"));
        assert!(prompt.contains("Boundary restrictions in effect:"));
        assert!(prompt.contains("Active capability bindings now:"));
        assert!(prompt.contains("- repository_hosting via Repository Hosting (1 active tool)"));
        assert!(prompt.contains("Requestable capability categories:\n- document_store"));
        assert!(prompt.contains(
            r#"TOOL:request_capability {"capability":"<category>","reason":"<why it is needed>"}"#
        ));
        assert!(prompt.contains("Manifest revision: 1"));
        assert!(prompt.contains("TOOL:github.issues"));
        assert!(
            !prompt.contains("TOOL:docs.search"),
            "inactive MCP tools must not be dumped into the active manifest"
        );
        assert_eq!(
            manifest
                .requestable_capabilities
                .iter()
                .map(|entry| entry.category.as_str())
                .collect::<Vec<_>>(),
            vec!["document_store"]
        );
        assert_eq!(manifest.active_capability_bindings.len(), 1);
        assert_eq!(
            manifest.active_capability_bindings[0].category,
            "repository_hosting"
        );
        assert_eq!(manifest.active_capability_bindings[0].active_tool_count, 1);
    }

    #[test]
    fn legacy_session_prompt_keeps_requestable_categories_visible() {
        let (managed_registry, tool_registry, _dir) = managed_registry_and_tools();
        let permission_policy = ProcessPermissionPolicy::interactive_chat_with_overrides(
            &tool_registry,
            Some(&ProcessPermissionOverrides::default()),
        )
        .expect("permission policy");

        let prompt = build_agent_system_prompt_for_process(
            &tool_registry,
            ToolCaller::AgentText,
            &permission_policy,
            Some(&managed_registry),
            None,
        );
        let manifest = build_agent_capability_manifest_for_process(
            &tool_registry,
            ToolCaller::AgentText,
            &permission_policy,
            Some(&managed_registry),
            None,
        );

        assert!(prompt.contains("Active capability bindings now:\n- none"));
        assert!(prompt.contains("Requestable capability categories:\n- document_store"));
        assert!(prompt.contains("- repository_hosting"));
        assert_eq!(
            manifest
                .requestable_capabilities
                .iter()
                .map(|entry| entry.category.as_str())
                .collect::<Vec<_>>(),
            vec!["document_store", "repository_hosting"]
        );
    }

    fn managed_registry_and_tools() -> (ManagedMcpRegistry, ToolRegistry, std::path::PathBuf) {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system time")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("bernos-prompt-manifest-{unique}"));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let db_path = dir.join("bernos.db");
        let mut storage = StorageService::open(&db_path).expect("open storage");
        let mut managed_registry = ManagedMcpRegistry::load(&mut storage, &[]).expect("registry");
        create_server(
            &mut storage,
            &mut managed_registry,
            "github",
            "repository_hosting",
        );
        create_server(
            &mut storage,
            &mut managed_registry,
            "docs",
            "document_store",
        );
        managed_registry
            .update_server(&mut storage, "github", |record| {
                record.capability_bindings = vec![CapabilityBinding {
                    category: "repository_hosting".to_string(),
                    preview_label: Some("Repository Hosting".to_string()),
                    tool_subset: vec!["issues".to_string()],
                }];
                Ok(())
            })
            .expect("github binding");
        managed_registry
            .update_server(&mut storage, "docs", |record| {
                record.capability_bindings = vec![CapabilityBinding {
                    category: "document_store".to_string(),
                    preview_label: Some("Document Store".to_string()),
                    tool_subset: vec!["search".to_string()],
                }];
                Ok(())
            })
            .expect("docs binding");

        let mut tool_registry = ToolRegistry::with_builtins();
        register_mcp_tool(&mut tool_registry, "github.issues", "github", "issues");
        register_mcp_tool(&mut tool_registry, "docs.search", "docs", "search");

        (managed_registry, tool_registry, dir)
    }

    fn create_server(
        storage: &mut StorageService,
        registry: &mut ManagedMcpRegistry,
        server_id: &str,
        category: &str,
    ) {
        registry
            .create_manual_server(
                storage,
                &ManagedMcpManualSpec {
                    server_id: server_id.to_string(),
                    display_name: server_id.to_string(),
                    description: None,
                    transport: McpTransportConfig::Stdio {
                        command: "echo".to_string(),
                        args: Vec::new(),
                        cwd: None,
                        env: BTreeMap::new(),
                        timeout_ms: 1_000,
                    },
                    trust_policy: McpTrustLevel::Trusted,
                    approval_policy: ManagedMcpApprovalPolicy::Direct,
                    roots_policy: ManagedMcpRootsPolicy::Enabled,
                    default_global_state: ManagedMcpGlobalState::GloballyEnabled,
                    tool_prefix: Some(server_id.to_string()),
                    exposed_tools: Vec::new(),
                    default_allowlisted: false,
                    capability_categories: vec![category.to_string()],
                },
            )
            .expect("create server");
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
            .expect("register mcp tool");
    }
}
