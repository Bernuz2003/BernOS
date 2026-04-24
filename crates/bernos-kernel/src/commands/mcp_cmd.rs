use std::collections::BTreeMap;
use std::path::PathBuf;

use bernos_control_models::{
    KernelEvent, ManagedMcpServerMutationResult, ManagedMcpServerRemovalResult,
    ManagedMcpServerTestResult, ManagedMcpServerUpdateRequest, McpRuntimeReloadResult,
};
use bernos_protocol::ControlErrorCode;
use serde::de::DeserializeOwned;
use serde::Deserialize;

use crate::config::{kernel_config, McpTransportConfig, McpTrustLevel};
use crate::diagnostics::audit::{self, AuditContext};
use crate::mcp::discovery_probe::probe_server;
use crate::mcp::registry::models::{
    CapabilityBinding, ManagedMcpApprovalPolicy, ManagedMcpDiscoveryStatus, ManagedMcpGlobalState,
    ManagedMcpRootsPolicy, ManagedMcpTestResult,
};
use crate::protocol;
use crate::tools::invocation::normalize_tool_name;

use super::context::McpCommandContext;
use super::diagnostics::log_event;

#[path = "mcp_cmd/catalog.rs"]
mod catalog;

pub(crate) use catalog::{
    handle_create_managed_mcp_server, handle_import_mcp_catalog_server,
    handle_list_mcp_catalog_providers, handle_search_mcp_catalog,
};

#[derive(Debug, Deserialize)]
struct ManagedMcpServerIdRequest {
    server_id: String,
}

struct NormalizedManagedMcpUpdate {
    display_name: String,
    description: Option<String>,
    transport: McpTransportConfig,
    trust_policy: McpTrustLevel,
    approval_policy: ManagedMcpApprovalPolicy,
    roots_policy: ManagedMcpRootsPolicy,
    default_global_state: ManagedMcpGlobalState,
    tool_prefix: Option<String>,
    exposed_tools: Vec<String>,
    default_allowlisted: bool,
    capability_bindings: Vec<CapabilityBinding>,
}

pub(crate) fn handle_patch_managed_mcp_server(
    ctx: McpCommandContext<'_>,
    payload: &[u8],
) -> Vec<u8> {
    let mut ctx = ctx;
    if let Some(response) = ensure_mcp_admin_allowed(&mut ctx, "PATCH_MANAGED_MCP_SERVER") {
        return response;
    }

    let request = match decode_payload::<ManagedMcpServerUpdateRequest>(
        &mut ctx,
        payload,
        ControlErrorCode::PatchManagedMcpServerInvalid,
        "PATCH_MANAGED_MCP_SERVER",
    ) {
        Ok(value) => value,
        Err(response) => return response,
    };
    let server_id = request.server_id.clone();
    let normalized = match normalize_update_request(request) {
        Ok(value) => value,
        Err(detail) => {
            return protocol::response_protocol_err_typed(
                ctx.client,
                ctx.request_id,
                ControlErrorCode::PatchManagedMcpServerInvalid,
                protocol::schema::ERROR,
                &detail,
            );
        }
    };

    let updated = match ctx
        .managed_mcp_registry
        .update_server(ctx.storage, &server_id, |record| {
            record.display_name = normalized.display_name;
            record.description = normalized.description;
            record.transport = normalized.transport;
            record.trust_policy = normalized.trust_policy;
            record.approval_policy = normalized.approval_policy;
            record.roots_policy = normalized.roots_policy;
            record.default_global_state = normalized.default_global_state;
            record.tool_prefix = normalized.tool_prefix;
            record.exposed_tools = normalized.exposed_tools;
            record.default_allowlisted = normalized.default_allowlisted;
            record.capability_bindings = normalized.capability_bindings;
            record.last_test_result = None;
            Ok(())
        }) {
        Ok(record) => record,
        Err(err) => {
            audit::record(
                ctx.storage,
                audit::MCP_MANAGED_SERVER_UPDATE_FAILED,
                format!("server_id={server_id} {err}"),
                AuditContext::default(),
            );
            return protocol::response_protocol_err_typed(
                ctx.client,
                ctx.request_id,
                ControlErrorCode::PatchManagedMcpServerFailed,
                protocol::schema::ERROR,
                &err.to_string(),
            );
        }
    };

    let result = ManagedMcpServerMutationResult {
        server: crate::mcp::view::managed_server_view(updated),
    };
    audit::record(
        ctx.storage,
        audit::MCP_MANAGED_SERVER_UPDATED,
        format!(
            "server_id={} global_state={} trust_policy={} approval_policy={} roots_policy={}",
            result.server.server_id,
            result.server.default_global_state,
            result.server.trust_policy,
            result.server.approval_policy,
            result.server.roots_policy
        ),
        AuditContext::default(),
    );
    ctx.pending_events.push(KernelEvent::LobbyChanged {
        reason: "managed_mcp_server_updated".to_string(),
    });
    log_event(
        "managed_mcp_server_updated",
        ctx.client_id,
        None,
        &result.server.server_id,
    );

    let payload_json =
        serde_json::to_string(&result).expect("ManagedMcpServerMutationResult serializable");
    protocol::response_protocol_ok(
        ctx.client,
        ctx.request_id,
        "PATCH_MANAGED_MCP_SERVER",
        protocol::schema::PATCH_MANAGED_MCP_SERVER,
        &result,
        Some(&payload_json),
    )
}

pub(crate) fn handle_remove_managed_mcp_server(
    ctx: McpCommandContext<'_>,
    payload: &[u8],
) -> Vec<u8> {
    let mut ctx = ctx;
    if let Some(response) = ensure_mcp_admin_allowed(&mut ctx, "REMOVE_MANAGED_MCP_SERVER") {
        return response;
    }

    let request = match decode_payload::<ManagedMcpServerIdRequest>(
        &mut ctx,
        payload,
        ControlErrorCode::RemoveManagedMcpServerInvalid,
        "REMOVE_MANAGED_MCP_SERVER",
    ) {
        Ok(value) => value,
        Err(response) => return response,
    };
    let server_id = request.server_id.trim();
    if server_id.is_empty() {
        return protocol::response_protocol_err_typed(
            ctx.client,
            ctx.request_id,
            ControlErrorCode::RemoveManagedMcpServerInvalid,
            protocol::schema::ERROR,
            "REMOVE_MANAGED_MCP_SERVER requires a non-empty server_id.",
        );
    }

    if let Err(err) = ctx
        .managed_mcp_registry
        .remove_server(ctx.storage, server_id)
    {
        audit::record(
            ctx.storage,
            audit::MCP_MANAGED_SERVER_REMOVE_FAILED,
            format!("server_id={server_id} {err}"),
            AuditContext::default(),
        );
        return protocol::response_protocol_err_typed(
            ctx.client,
            ctx.request_id,
            ControlErrorCode::RemoveManagedMcpServerFailed,
            protocol::schema::ERROR,
            &err.to_string(),
        );
    }

    let result = ManagedMcpServerRemovalResult {
        server_id: server_id.to_string(),
    };
    audit::record(
        ctx.storage,
        audit::MCP_MANAGED_SERVER_REMOVED,
        format!("server_id={server_id}"),
        AuditContext::default(),
    );
    ctx.pending_events.push(KernelEvent::LobbyChanged {
        reason: "managed_mcp_server_removed".to_string(),
    });
    log_event("managed_mcp_server_removed", ctx.client_id, None, server_id);

    let payload_json =
        serde_json::to_string(&result).expect("ManagedMcpServerRemovalResult serializable");
    protocol::response_protocol_ok(
        ctx.client,
        ctx.request_id,
        "REMOVE_MANAGED_MCP_SERVER",
        protocol::schema::REMOVE_MANAGED_MCP_SERVER,
        &result,
        Some(&payload_json),
    )
}

pub(crate) fn handle_test_managed_mcp_server(
    ctx: McpCommandContext<'_>,
    payload: &[u8],
) -> Vec<u8> {
    let mut ctx = ctx;
    if let Some(response) = ensure_mcp_admin_allowed(&mut ctx, "TEST_MANAGED_MCP_SERVER") {
        return response;
    }

    let request = match decode_payload::<ManagedMcpServerIdRequest>(
        &mut ctx,
        payload,
        ControlErrorCode::TestManagedMcpServerInvalid,
        "TEST_MANAGED_MCP_SERVER",
    ) {
        Ok(value) => value,
        Err(response) => return response,
    };
    let server_id = request.server_id.trim();
    if server_id.is_empty() {
        return protocol::response_protocol_err_typed(
            ctx.client,
            ctx.request_id,
            ControlErrorCode::TestManagedMcpServerInvalid,
            protocol::schema::ERROR,
            "TEST_MANAGED_MCP_SERVER requires a non-empty server_id.",
        );
    }

    let record = match ctx.managed_mcp_registry.server(server_id).cloned() {
        Some(record) => record,
        None => {
            return protocol::response_protocol_err_typed(
                ctx.client,
                ctx.request_id,
                ControlErrorCode::TestManagedMcpServerFailed,
                protocol::schema::ERROR,
                &format!("Managed MCP server '{server_id}' was not found."),
            );
        }
    };
    let Some(probe_config) = record.to_probe_config() else {
        return protocol::response_protocol_err_typed(
            ctx.client,
            ctx.request_id,
            ControlErrorCode::TestManagedMcpServerInvalid,
            protocol::schema::ERROR,
            &format!(
                "Managed MCP server '{}' does not have a complete runtime transport configuration.",
                server_id
            ),
        );
    };

    let tested_at_ms = crate::storage::current_timestamp_ms();
    let probe_result = probe_server(&probe_config);

    let result = match probe_result {
        Ok(probe) => {
            let discovered_tools = probe
                .tools
                .iter()
                .filter_map(|tool| {
                    crate::mcp::view::discovered_tool_preview(
                        &probe_config,
                        tool,
                        record.default_allowlisted,
                        matches!(
                            record.approval_policy,
                            ManagedMcpApprovalPolicy::ApprovalRequired
                        ),
                        &record.trust_policy,
                    )
                })
                .collect::<Vec<_>>();
            let prompts = probe
                .prompts
                .iter()
                .map(crate::mcp::view::prompt_preview)
                .collect::<Vec<_>>();
            let resources = probe
                .resources
                .iter()
                .map(crate::mcp::view::resource_preview)
                .collect::<Vec<_>>();
            let summary =
                ManagedMcpTestResult::success(tested_at_ms, 0, 0, 0, Some(probe.latency_ms))
                    .with_preview(discovered_tools.clone(), prompts.clone(), resources.clone());

            if let Err(err) =
                ctx.managed_mcp_registry
                    .update_server(ctx.storage, server_id, |managed| {
                        managed.discovery_status = ManagedMcpDiscoveryStatus::Cached;
                        managed.last_test_result = Some(summary.clone());
                        Ok(())
                    })
            {
                audit::record(
                    ctx.storage,
                    audit::MCP_MANAGED_SERVER_TEST_FAILED,
                    format!("server_id={server_id} {err}"),
                    AuditContext::default(),
                );
                return protocol::response_protocol_err_typed(
                    ctx.client,
                    ctx.request_id,
                    ControlErrorCode::TestManagedMcpServerFailed,
                    protocol::schema::ERROR,
                    &err.to_string(),
                );
            }

            audit::record(
                ctx.storage,
                audit::MCP_MANAGED_SERVER_TEST_COMPLETED,
                format!(
                    "server_id={} reachable=true tools={} prompts={} resources={} latency_ms={}",
                    server_id,
                    discovered_tools.len(),
                    prompts.len(),
                    resources.len(),
                    probe.latency_ms
                ),
                AuditContext::default(),
            );

            ManagedMcpServerTestResult {
                server_id: server_id.to_string(),
                display_name: record.display_name.clone(),
                reachable: true,
                tested_at_ms,
                detail: None,
                tool_count: discovered_tools.len(),
                prompt_count: prompts.len(),
                resource_count: resources.len(),
                latency_ms: Some(probe.latency_ms),
                discovered_tools: discovered_tools
                    .iter()
                    .map(crate::mcp::view::managed_discovered_tool_view)
                    .collect(),
                prompts: prompts
                    .iter()
                    .map(crate::mcp::view::managed_prompt_view)
                    .collect(),
                resources: resources
                    .iter()
                    .map(crate::mcp::view::managed_resource_view)
                    .collect(),
            }
        }
        Err(detail) => {
            let summary = ManagedMcpTestResult::failure(tested_at_ms, detail.clone());
            if let Err(err) =
                ctx.managed_mcp_registry
                    .update_server(ctx.storage, server_id, |managed| {
                        managed.discovery_status = ManagedMcpDiscoveryStatus::Failed;
                        managed.last_test_result = Some(summary.clone());
                        Ok(())
                    })
            {
                audit::record(
                    ctx.storage,
                    audit::MCP_MANAGED_SERVER_TEST_FAILED,
                    format!("server_id={server_id} {err}"),
                    AuditContext::default(),
                );
                return protocol::response_protocol_err_typed(
                    ctx.client,
                    ctx.request_id,
                    ControlErrorCode::TestManagedMcpServerFailed,
                    protocol::schema::ERROR,
                    &err.to_string(),
                );
            }

            audit::record(
                ctx.storage,
                audit::MCP_MANAGED_SERVER_TEST_FAILED,
                format!("server_id={} {detail}", server_id),
                AuditContext::default(),
            );

            ManagedMcpServerTestResult {
                server_id: server_id.to_string(),
                display_name: record.display_name.clone(),
                reachable: false,
                tested_at_ms,
                detail: Some(detail),
                tool_count: 0,
                prompt_count: 0,
                resource_count: 0,
                latency_ms: None,
                discovered_tools: Vec::new(),
                prompts: Vec::new(),
                resources: Vec::new(),
            }
        }
    };

    ctx.pending_events.push(KernelEvent::LobbyChanged {
        reason: "managed_mcp_server_tested".to_string(),
    });
    log_event(
        "managed_mcp_server_tested",
        ctx.client_id,
        None,
        &format!("{} reachable={}", result.server_id, result.reachable),
    );

    let payload_json =
        serde_json::to_string(&result).expect("ManagedMcpServerTestResult serializable");
    protocol::response_protocol_ok(
        ctx.client,
        ctx.request_id,
        "TEST_MANAGED_MCP_SERVER",
        protocol::schema::TEST_MANAGED_MCP_SERVER,
        &result,
        Some(&payload_json),
    )
}

pub(crate) fn handle_reload_mcp_runtime(ctx: McpCommandContext<'_>, payload: &[u8]) -> Vec<u8> {
    let mut ctx = ctx;
    if let Some(response) = ensure_mcp_admin_allowed(&mut ctx, "RELOAD_MCP_RUNTIME") {
        return response;
    }

    if !String::from_utf8_lossy(payload).trim().is_empty() {
        return protocol::response_protocol_err_typed(
            ctx.client,
            ctx.request_id,
            ControlErrorCode::ReloadMcpRuntimeInvalid,
            protocol::schema::ERROR,
            "RELOAD_MCP_RUNTIME does not accept a payload.",
        );
    }

    let Some(manager) = ctx.mcp_runtime_manager.as_deref_mut() else {
        return protocol::response_protocol_err_typed(
            ctx.client,
            ctx.request_id,
            ControlErrorCode::ReloadMcpRuntimeFailed,
            protocol::schema::ERROR,
            "MCP runtime manager is unavailable in this control context.",
        );
    };

    match manager.reload(ctx.managed_mcp_registry, ctx.tool_registry) {
        Ok(report) => {
            let result = McpRuntimeReloadResult {
                global_runtime_enabled: report.global_runtime_enabled,
                previous_server_ids: report.previous_server_ids.clone(),
                active_server_ids: report.active_server_ids.clone(),
                removed_server_ids: report.removed_server_ids.clone(),
                added_server_ids: report.added_server_ids.clone(),
                previous_tool_count: report.previous_tool_count,
                active_tool_count: report.active_tool_count,
            };
            audit::record(
                ctx.storage,
                audit::MCP_RUNTIME_RELOAD_COMPLETED,
                format!(
                    "global_enabled={} previous_servers={} active_servers={} added_servers={} removed_servers={} previous_tools={} active_tools={}",
                    result.global_runtime_enabled,
                    result.previous_server_ids.join(","),
                    result.active_server_ids.join(","),
                    result.added_server_ids.join(","),
                    result.removed_server_ids.join(","),
                    result.previous_tool_count,
                    result.active_tool_count
                ),
                AuditContext::default(),
            );
            ctx.pending_events.push(KernelEvent::LobbyChanged {
                reason: "mcp_runtime_reloaded".to_string(),
            });
            log_event(
                "mcp_runtime_reloaded",
                ctx.client_id,
                None,
                &format!(
                    "active_servers={} active_tools={}",
                    result.active_server_ids.join(","),
                    result.active_tool_count
                ),
            );
            let payload_json =
                serde_json::to_string(&result).expect("McpRuntimeReloadResult serializable");
            protocol::response_protocol_ok(
                ctx.client,
                ctx.request_id,
                "RELOAD_MCP_RUNTIME",
                protocol::schema::RELOAD_MCP_RUNTIME,
                &result,
                Some(&payload_json),
            )
        }
        Err(err) => {
            audit::record(
                ctx.storage,
                audit::MCP_RUNTIME_RELOAD_FAILED,
                err.to_string(),
                AuditContext::default(),
            );
            protocol::response_protocol_err_typed(
                ctx.client,
                ctx.request_id,
                ControlErrorCode::ReloadMcpRuntimeFailed,
                protocol::schema::ERROR,
                &err.to_string(),
            )
        }
    }
}

fn ensure_mcp_admin_allowed(ctx: &mut McpCommandContext<'_>, opcode: &str) -> Option<Vec<u8>> {
    if kernel_config().auth.disabled {
        return Some(protocol::response_protocol_err_typed(
            ctx.client,
            ctx.request_id,
            ControlErrorCode::McpAdminForbidden,
            protocol::schema::ERROR,
            &format!(
                "{} requires auth.enabled so the kernel can establish a privileged admin session.",
                opcode
            ),
        ));
    }

    if !ctx.client.enabled_capabilities.contains("mcp_admin_v1") {
        return Some(protocol::response_protocol_err_typed(
            ctx.client,
            ctx.request_id,
            ControlErrorCode::CapabilityRequired,
            protocol::schema::ERROR,
            &format!(
                "{} requires HELLO negotiation with capability 'mcp_admin_v1'.",
                opcode
            ),
        ));
    }

    None
}

fn decode_payload<T: DeserializeOwned>(
    ctx: &mut McpCommandContext<'_>,
    payload: &[u8],
    invalid_code: ControlErrorCode,
    opcode: &str,
) -> Result<T, Vec<u8>> {
    let payload_text = String::from_utf8_lossy(payload).trim().to_string();
    if payload_text.is_empty() {
        return Err(protocol::response_protocol_err_typed(
            ctx.client,
            ctx.request_id,
            invalid_code,
            protocol::schema::ERROR,
            &format!("{opcode} requires a JSON payload."),
        ));
    }

    serde_json::from_str::<T>(&payload_text).map_err(|err| {
        protocol::response_protocol_err_typed(
            ctx.client,
            ctx.request_id,
            invalid_code,
            protocol::schema::ERROR,
            &format!("{opcode} payload is invalid JSON: {err}"),
        )
    })
}

fn normalize_update_request(
    request: ManagedMcpServerUpdateRequest,
) -> Result<NormalizedManagedMcpUpdate, String> {
    let display_name = request.display_name.trim().to_string();
    if display_name.is_empty() {
        return Err("managed MCP display_name cannot be empty".to_string());
    }
    let transport = normalize_transport(request.transport)?;
    let tool_prefix = normalize_optional_tool_name(request.tool_prefix, "tool_prefix")?;
    let exposed_tools = normalize_tool_names(request.exposed_tools, "exposed_tools")?;
    let capability_categories =
        catalog::normalize_capability_categories(request.capability_categories)?
            .unwrap_or_default();

    Ok(NormalizedManagedMcpUpdate {
        capability_bindings: crate::mcp::registry::capabilities::resolved_capability_bindings(
            &capability_categories,
            Some(display_name.as_str()),
            request.server_id.as_str(),
            display_name.as_str(),
            tool_prefix.as_deref(),
            &transport,
            &exposed_tools,
        ),
        display_name,
        description: normalize_optional_text(request.description),
        transport,
        trust_policy: request.trust_policy.parse::<McpTrustLevel>()?,
        approval_policy: request
            .approval_policy
            .parse::<ManagedMcpApprovalPolicy>()?,
        roots_policy: request.roots_policy.parse::<ManagedMcpRootsPolicy>()?,
        default_global_state: request
            .default_global_state
            .parse::<ManagedMcpGlobalState>()?,
        tool_prefix,
        exposed_tools,
        default_allowlisted: request.default_allowlisted,
    })
}

fn normalize_transport(
    transport: bernos_control_models::ManagedMcpTransportConfigView,
) -> Result<McpTransportConfig, String> {
    match transport {
        bernos_control_models::ManagedMcpTransportConfigView::Stdio {
            command,
            args,
            cwd,
            env,
            timeout_ms,
        } => {
            let command = command.trim().to_string();
            if command.is_empty() {
                return Err("managed MCP stdio transport requires a non-empty command".to_string());
            }

            Ok(McpTransportConfig::Stdio {
                command,
                args: args
                    .into_iter()
                    .map(|arg| arg.trim().to_string())
                    .filter(|arg| !arg.is_empty())
                    .collect(),
                cwd: cwd.and_then(|value| {
                    let trimmed = value.trim().to_string();
                    if trimmed.is_empty() {
                        None
                    } else {
                        Some(PathBuf::from(trimmed))
                    }
                }),
                env: normalize_env_map(env)?,
                timeout_ms: timeout_ms.max(1),
            })
        }
    }
}

fn normalize_env_map(env: BTreeMap<String, String>) -> Result<BTreeMap<String, String>, String> {
    let mut normalized = BTreeMap::new();
    for (key, value) in env {
        let key = key.trim().to_string();
        if key.is_empty() {
            return Err("managed MCP transport env keys cannot be empty".to_string());
        }
        normalized.insert(key, value);
    }
    Ok(normalized)
}

fn normalize_optional_text(value: Option<String>) -> Option<String> {
    value.and_then(|raw| {
        let trimmed = raw.trim().to_string();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        }
    })
}

fn normalize_optional_tool_name(
    value: Option<String>,
    field_name: &str,
) -> Result<Option<String>, String> {
    match value.and_then(|raw| {
        let trimmed = raw.trim().to_string();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        }
    }) {
        Some(raw) => normalize_tool_name(&raw)
            .map(Some)
            .map_err(|_| format!("{field_name} contains an invalid tool-compatible identifier")),
        None => Ok(None),
    }
}

fn normalize_tool_names(values: Vec<String>, field_name: &str) -> Result<Vec<String>, String> {
    let mut normalized = Vec::new();
    for value in values {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            continue;
        }
        let normalized_name = normalize_tool_name(trimmed)
            .map_err(|_| format!("{field_name} contains an invalid tool name '{trimmed}'"))?;
        if !normalized.contains(&normalized_name) {
            normalized.push(normalized_name);
        }
    }
    Ok(normalized)
}

#[cfg(test)]
#[path = "tests/mcp_cmd.rs"]
mod tests;
