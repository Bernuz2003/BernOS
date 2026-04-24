use bernos_control_models::{
    CapabilityCategoryView, ManagedMcpServerView, McpCatalogProviderView, McpDiscoveredToolView,
    McpPromptView, McpResourceView, McpServerStatusView, McpStatusView,
};
use std::collections::BTreeMap;

use super::view::StatusSnapshotDeps;

pub(super) fn build_mcp_status_view(deps: &StatusSnapshotDeps<'_>) -> Option<McpStatusView> {
    let snapshot = deps
        .mcp_runtime_manager
        .and_then(|manager| manager.status_snapshot())
        .unwrap_or_default();
    let managed_servers: Vec<ManagedMcpServerView> = deps
        .managed_mcp_registry
        .servers()
        .map(crate::mcp::view::managed_server_view)
        .collect();
    let catalog_providers: Vec<McpCatalogProviderView> =
        crate::mcp::catalog::provider::builtin_provider_descriptors()
            .into_iter()
            .map(|provider| McpCatalogProviderView {
                provider_id: provider.provider_id,
                label: provider.label,
                description: provider.description,
                official: provider.official,
            })
            .collect();
    let mut categories = BTreeMap::<String, CapabilityCategoryView>::new();
    for server in deps.managed_mcp_registry.servers() {
        if !server.is_globally_enabled() {
            continue;
        }
        for binding in &server.capability_bindings {
            let entry = categories
                .entry(binding.category.clone())
                .or_insert_with(|| CapabilityCategoryView {
                    category: binding.category.clone(),
                    preview_label: binding.preview_label.clone(),
                    backing_server_ids: Vec::new(),
                    binding_count: 0,
                });
            if entry.preview_label.is_none() {
                entry.preview_label = binding.preview_label.clone();
            }
            if !entry.backing_server_ids.contains(&server.server_id) {
                entry.backing_server_ids.push(server.server_id.clone());
            }
            entry.binding_count += 1;
        }
    }
    let available_capability_categories = categories.into_values().collect::<Vec<_>>();

    if snapshot.servers.is_empty()
        && managed_servers.is_empty()
        && catalog_providers.is_empty()
        && available_capability_categories.is_empty()
    {
        return None;
    }

    Some(McpStatusView {
        servers: snapshot
            .servers
            .into_iter()
            .map(|server| McpServerStatusView {
                server_id: server.server_id,
                label: server.label,
                transport: server.transport,
                trust_level: server.trust_level,
                auth_mode: server.auth_mode,
                health: server.health,
                tool_prefix: server.tool_prefix,
                enabled: server.enabled,
                connected: server.connected,
                default_allowlisted: server.default_allowlisted,
                approval_required: server.approval_required,
                roots_enabled: server.roots_enabled,
                exposed_tools: server.exposed_tools,
                discovered_tools: server
                    .discovered_tools
                    .into_iter()
                    .map(|tool| McpDiscoveredToolView {
                        bernos_tool_name: tool.bernos_tool_name,
                        target_name: tool.target_name,
                        title: tool.title,
                        description: tool.description,
                        dangerous: tool.dangerous,
                        default_allowlisted: tool.default_allowlisted,
                        approval_required: tool.approval_required,
                        read_only_hint: tool.read_only_hint,
                        destructive_hint: tool.destructive_hint,
                        idempotent_hint: tool.idempotent_hint,
                        open_world_hint: tool.open_world_hint,
                    })
                    .collect(),
                prompts: server
                    .prompts
                    .into_iter()
                    .map(|prompt| McpPromptView {
                        name: prompt.name,
                        title: prompt.title,
                        description: prompt.description,
                    })
                    .collect(),
                resources: server
                    .resources
                    .into_iter()
                    .map(|resource| McpResourceView {
                        name: resource.name,
                        title: resource.title,
                        uri: resource.uri,
                        description: resource.description,
                        mime_type: resource.mime_type,
                    })
                    .collect(),
                last_latency_ms: server.last_latency_ms,
                last_error: server.last_error,
            })
            .collect(),
        managed_servers,
        catalog_providers,
        available_capability_categories,
    })
}
