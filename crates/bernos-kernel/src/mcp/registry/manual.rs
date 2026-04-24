use crate::config::{McpTransportConfig, McpTrustLevel};
use crate::mcp::registry::capabilities::resolved_capability_bindings;
use crate::mcp::registry::import::{normalize_managed_server_id, ManagedMcpImportError};
use crate::mcp::registry::models::{
    ManagedMcpApprovalPolicy, ManagedMcpDiscoveryStatus, ManagedMcpGlobalState,
    ManagedMcpRootsPolicy, ManagedMcpServerRecord, ManagedMcpSourceKind,
};
use crate::tools::invocation::normalize_tool_name;

#[derive(Debug, Clone)]
pub(crate) struct ManagedMcpManualSpec {
    pub(crate) server_id: String,
    pub(crate) display_name: String,
    pub(crate) description: Option<String>,
    pub(crate) transport: McpTransportConfig,
    pub(crate) trust_policy: McpTrustLevel,
    pub(crate) approval_policy: ManagedMcpApprovalPolicy,
    pub(crate) roots_policy: ManagedMcpRootsPolicy,
    pub(crate) default_global_state: ManagedMcpGlobalState,
    pub(crate) tool_prefix: Option<String>,
    pub(crate) exposed_tools: Vec<String>,
    pub(crate) default_allowlisted: bool,
    pub(crate) capability_categories: Vec<String>,
}

pub(crate) fn build_manual_record(
    spec: &ManagedMcpManualSpec,
    now_ms: i64,
) -> Result<ManagedMcpServerRecord, ManagedMcpImportError> {
    let server_id = normalize_managed_server_id(&spec.server_id)?;
    let tool_prefix = spec
        .tool_prefix
        .as_deref()
        .map(normalize_tool_name)
        .transpose()
        .map_err(ManagedMcpImportError::InvalidToolName)?;

    let mut exposed_tools = Vec::new();
    for tool in &spec.exposed_tools {
        let normalized =
            normalize_tool_name(tool).map_err(ManagedMcpImportError::InvalidToolName)?;
        if !exposed_tools.contains(&normalized) {
            exposed_tools.push(normalized);
        }
    }

    Ok(ManagedMcpServerRecord {
        server_id: server_id.clone(),
        source_kind: ManagedMcpSourceKind::Manual,
        provider_id: None,
        package_ref: None,
        display_name: spec.display_name.clone(),
        description: spec.description.clone(),
        transport: spec.transport.clone(),
        install_spec: None,
        env_requirements: Vec::new(),
        auth_requirements: Vec::new(),
        trust_policy: spec.trust_policy.clone(),
        approval_policy: spec.approval_policy.clone(),
        roots_policy: spec.roots_policy.clone(),
        default_global_state: spec.default_global_state.clone(),
        discovery_cache: None,
        discovery_status: ManagedMcpDiscoveryStatus::Unknown,
        last_test_result: None,
        capability_bindings: resolved_capability_bindings(
            &spec.capability_categories,
            Some(spec.display_name.as_str()),
            server_id.as_str(),
            spec.display_name.as_str(),
            tool_prefix.as_deref(),
            &spec.transport,
            &exposed_tools,
        ),
        tool_prefix,
        exposed_tools,
        default_allowlisted: spec.default_allowlisted,
        removed: false,
        created_at_ms: now_ms,
        updated_at_ms: now_ms,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    use crate::config::{McpTransportConfig, McpTrustLevel};
    use crate::mcp::registry::models::{
        ManagedMcpApprovalPolicy, ManagedMcpGlobalState, ManagedMcpRootsPolicy,
    };

    use super::{build_manual_record, ManagedMcpManualSpec};

    #[test]
    fn builds_manual_record_with_normalized_bindings_and_tool_names() {
        let record = build_manual_record(
            &ManagedMcpManualSpec {
                server_id: "Acme GitHub".to_string(),
                display_name: "Acme GitHub".to_string(),
                description: Some("Manual MCP".to_string()),
                transport: McpTransportConfig::Stdio {
                    command: "npx".to_string(),
                    args: vec!["@acme/github-mcp".to_string()],
                    cwd: Some(PathBuf::from(".")),
                    env: BTreeMap::new(),
                    timeout_ms: 10_000,
                },
                trust_policy: McpTrustLevel::Trusted,
                approval_policy: ManagedMcpApprovalPolicy::Direct,
                roots_policy: ManagedMcpRootsPolicy::Enabled,
                default_global_state: ManagedMcpGlobalState::InstalledDisabled,
                tool_prefix: Some("acme_gh".to_string()),
                exposed_tools: vec!["repo.read".to_string(), "repo.read".to_string()],
                default_allowlisted: true,
                capability_categories: vec!["repository".to_string(), "issues".to_string()],
            },
            42,
        )
        .expect("build manual record");

        assert_eq!(record.server_id, "acme-github");
        assert_eq!(record.source_kind.as_str(), "manual");
        assert_eq!(record.tool_prefix.as_deref(), Some("acme_gh"));
        assert_eq!(record.exposed_tools, vec!["repo.read".to_string()]);
        assert_eq!(record.capability_bindings.len(), 2);
        assert_eq!(record.capability_bindings[0].category, "repository_hosting");
        assert_eq!(record.capability_bindings[1].category, "issue_tracker");
    }
}
