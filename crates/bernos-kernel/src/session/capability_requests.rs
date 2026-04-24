use std::collections::BTreeSet;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::mcp::registry::ManagedMcpRegistry;
use crate::process::{
    PendingCapabilityBindingCandidate, PendingCapabilityRequest,
    PendingCapabilityRequestResolutionState,
};
use crate::storage::current_timestamp_ms;

use super::{normalize_session_capability_selection, SessionCapabilitySelection};

static CAPABILITY_REQUEST_COUNTER: AtomicU64 = AtomicU64::new(1);

fn next_capability_request_id() -> String {
    let seq = CAPABILITY_REQUEST_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("capreq-{}-{seq}", current_timestamp_ms())
}

pub(crate) fn requestable_session_capability_categories(
    managed_registry: &ManagedMcpRegistry,
    selection: Option<&SessionCapabilitySelection>,
) -> BTreeSet<String> {
    let mut categories = super::available_session_capability_categories(managed_registry);
    if let Some(selection) = selection {
        for category in &selection.categories {
            categories.remove(category);
        }
    }
    categories
}

pub(crate) fn build_pending_capability_request(
    session_id: &str,
    pid: u64,
    requested_categories: Vec<String>,
    reason: &str,
    selection: Option<&SessionCapabilitySelection>,
    managed_registry: &ManagedMcpRegistry,
) -> Result<PendingCapabilityRequest, String> {
    let reason = reason.trim();
    if reason.is_empty() {
        return Err("request_capability requires a non-empty reason".to_string());
    }

    let normalized =
        normalize_session_capability_selection(requested_categories, managed_registry)?;
    if normalized.categories.is_empty() {
        return Err("request_capability requires at least one category".to_string());
    }

    let requestable = requestable_session_capability_categories(managed_registry, selection);
    let mut requested = Vec::new();
    for category in normalized.categories {
        if !requestable.contains(&category) {
            return Err(format!(
                "capability category '{category}' is not requestable for this session"
            ));
        }
        requested.push(category);
    }

    let mut candidate_bindings = managed_registry
        .servers()
        .flat_map(|server| {
            server.capability_bindings.iter().filter_map(|binding| {
                requested
                    .contains(&binding.category)
                    .then(|| PendingCapabilityBindingCandidate {
                        category: binding.category.clone(),
                        server_id: server.server_id.clone(),
                        server_display_name: Some(server.display_name.clone()),
                        preview_label: binding.preview_label.clone(),
                        tool_names: if binding.tool_subset.is_empty() {
                            server.exposed_tools.clone()
                        } else {
                            binding.tool_subset.clone()
                        },
                    })
            })
        })
        .collect::<Vec<_>>();
    candidate_bindings.sort_by(|left, right| {
        (
            left.category.as_str(),
            left.server_display_name
                .as_deref()
                .unwrap_or(left.server_id.as_str()),
            left.server_id.as_str(),
        )
            .cmp(&(
                right.category.as_str(),
                right
                    .server_display_name
                    .as_deref()
                    .unwrap_or(right.server_id.as_str()),
                right.server_id.as_str(),
            ))
    });
    candidate_bindings.dedup_by(|left, right| {
        left.category == right.category && left.server_id == right.server_id
    });

    if candidate_bindings.is_empty() {
        return Err(
            "request_capability did not resolve any candidate managed MCP bindings".to_string(),
        );
    }

    Ok(PendingCapabilityRequest {
        request_id: next_capability_request_id(),
        session_id: session_id.to_string(),
        pid,
        requested_categories: requested,
        reason: reason.to_string(),
        candidate_bindings,
        requested_at_ms: current_timestamp_ms(),
        resolution_state: PendingCapabilityRequestResolutionState::Pending,
    })
}

pub(crate) fn merge_session_capability_selection(
    existing: Option<&SessionCapabilitySelection>,
    requested_categories: &[String],
) -> SessionCapabilitySelection {
    let mut categories = existing
        .map(|selection| {
            selection
                .categories
                .iter()
                .cloned()
                .collect::<BTreeSet<_>>()
        })
        .unwrap_or_default();
    for category in requested_categories {
        categories.insert(category.clone());
    }
    SessionCapabilitySelection::new(categories.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use crate::config::{McpTransportConfig, McpTrustLevel};
    use crate::mcp::registry::manual::ManagedMcpManualSpec;
    use crate::mcp::registry::models::{
        CapabilityBinding, ManagedMcpApprovalPolicy, ManagedMcpGlobalState, ManagedMcpRootsPolicy,
    };
    use crate::storage::StorageService;

    use super::{
        build_pending_capability_request, merge_session_capability_selection,
        requestable_session_capability_categories, SessionCapabilitySelection,
    };

    fn temp_db_path(label: &str) -> PathBuf {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system time")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("bernos-{label}-{unique}"));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        dir.join("db.sqlite")
    }

    #[test]
    fn requestable_categories_exclude_active_selection() {
        let mut storage =
            StorageService::open(&temp_db_path("capreq-requestable")).expect("storage");
        let mut registry =
            crate::mcp::registry::ManagedMcpRegistry::load(&mut storage, &[]).expect("registry");

        registry
            .create_manual_server(
                &mut storage,
                &ManagedMcpManualSpec {
                    server_id: "github".to_string(),
                    display_name: "GitHub".to_string(),
                    description: None,
                    transport: McpTransportConfig::Stdio {
                        command: "echo".to_string(),
                        args: Vec::new(),
                        cwd: None,
                        env: Default::default(),
                        timeout_ms: 1_000,
                    },
                    trust_policy: McpTrustLevel::Trusted,
                    approval_policy: ManagedMcpApprovalPolicy::Direct,
                    roots_policy: ManagedMcpRootsPolicy::Enabled,
                    default_global_state: ManagedMcpGlobalState::GloballyEnabled,
                    tool_prefix: None,
                    exposed_tools: vec!["issues".to_string()],
                    default_allowlisted: false,
                    capability_categories: vec!["repository_hosting".to_string()],
                },
            )
            .expect("create github");

        let requestable = requestable_session_capability_categories(
            &registry,
            Some(&SessionCapabilitySelection {
                categories: vec!["repository_hosting".to_string()],
                ..SessionCapabilitySelection::default()
            }),
        );
        assert!(requestable.is_empty());
    }

    #[test]
    fn builds_pending_request_for_requestable_category() {
        let mut storage = StorageService::open(&temp_db_path("capreq-build")).expect("storage");
        let mut registry =
            crate::mcp::registry::ManagedMcpRegistry::load(&mut storage, &[]).expect("registry");
        registry
            .create_manual_server(
                &mut storage,
                &ManagedMcpManualSpec {
                    server_id: "github".to_string(),
                    display_name: "GitHub".to_string(),
                    description: None,
                    transport: McpTransportConfig::Stdio {
                        command: "echo".to_string(),
                        args: Vec::new(),
                        cwd: None,
                        env: Default::default(),
                        timeout_ms: 1_000,
                    },
                    trust_policy: McpTrustLevel::Trusted,
                    approval_policy: ManagedMcpApprovalPolicy::Direct,
                    roots_policy: ManagedMcpRootsPolicy::Enabled,
                    default_global_state: ManagedMcpGlobalState::GloballyEnabled,
                    tool_prefix: None,
                    exposed_tools: vec!["issues".to_string(), "pull_requests".to_string()],
                    default_allowlisted: false,
                    capability_categories: vec!["repository_hosting".to_string()],
                },
            )
            .expect("create github");
        registry
            .update_server(&mut storage, "github", |record| {
                record.capability_bindings = vec![CapabilityBinding {
                    category: "repository_hosting".to_string(),
                    preview_label: Some("GitHub".to_string()),
                    tool_subset: vec!["issues".to_string()],
                }];
                Ok(())
            })
            .expect("update bindings");

        let request = build_pending_capability_request(
            "sess-1",
            41,
            vec!["repository_hosting".to_string()],
            "Need repository access",
            Some(&SessionCapabilitySelection::default()),
            &registry,
        )
        .expect("request");

        assert_eq!(request.requested_categories, vec!["repository_hosting"]);
        assert_eq!(request.candidate_bindings.len(), 1);
        assert_eq!(request.candidate_bindings[0].server_id, "github");
        assert_eq!(request.candidate_bindings[0].tool_names, vec!["issues"]);
    }

    #[test]
    fn merge_selection_unions_requested_categories() {
        let merged = merge_session_capability_selection(
            Some(&SessionCapabilitySelection {
                categories: vec!["document_store".to_string()],
                ..SessionCapabilitySelection::default()
            }),
            &[
                "repository_hosting".to_string(),
                "document_store".to_string(),
            ],
        );

        assert_eq!(
            merged.categories,
            vec![
                "document_store".to_string(),
                "repository_hosting".to_string()
            ]
        );
    }
}
