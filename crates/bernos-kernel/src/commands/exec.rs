use crate::policy::resolve_exec_policy;
use crate::process::ProcessLifecyclePolicy;
use crate::protocol;
use crate::scheduler::ProcessPriority;
use crate::scheduler::ProcessQuota;
use crate::services::model_runtime::{activate_model_target, ModelActivationError};
use crate::services::process_runtime::{spawn_managed_process_with_session, ManagedProcessRequest};
use crate::session::{
    compile_interactive_chat_allowed_tools, normalize_session_capability_selection,
    SessionCapabilitySelection,
};
use crate::tools::invocation::{
    FilesystemBoundaryPolicy, ProcessPathGrant, ProcessPermissionOverrides,
    ProcessPermissionPolicy, ToolCaller, WebBoundaryPolicy,
};
use bernos_control_models::{ExecStartPayload, KernelEvent};
use bernos_protocol::ControlErrorCode;
use serde::Deserialize;

use super::context::ExecCommandContext;
use super::diagnostics::log_event;

/// Handle the EXEC opcode: spawn a new inference process.
///
/// Returns `None` if an early-return response was written directly to the
/// client output buffer (e.g. on error), or `Some(response)` on success.
pub(crate) fn handle_exec(ctx: ExecCommandContext<'_>, payload: &[u8]) -> Option<Vec<u8>> {
    let ExecCommandContext {
        client,
        request_id,
        memory,
        runtime_registry,
        resource_governor,
        model_catalog,
        scheduler,
        in_flight: _in_flight,
        client_id,
        pending_events,
        metrics,
        session_registry,
        storage,
        tool_registry,
        managed_mcp_registry,
    } = ctx;

    let requested = match parse_exec_request(payload) {
        Ok(requested) => requested,
        Err(detail) => {
            return Some(protocol::response_protocol_err_typed(
                client,
                request_id,
                ControlErrorCode::SpawnFailed,
                protocol::schema::ERROR,
                &detail,
            ));
        }
    };
    let ResolvedExecRequest {
        prompt_raw,
        quota_override,
        requested_allowed_tools,
        requested_path_scopes,
        requested_path_grants,
        requested_capability_categories,
        requested_filesystem_boundary,
        requested_web_boundary,
    } = requested;
    let resolved = resolve_exec_policy(&prompt_raw);
    let workload = resolved.workload;
    let hinted_workload = resolved.hinted_workload;
    let prompt = resolved.prompt;
    if prompt.trim().is_empty() {
        return Some(protocol::response_protocol_err_typed(
            client,
            request_id,
            ControlErrorCode::MissingPrompt,
            protocol::schema::ERROR,
            "EXEC requires a non-empty prompt",
        ));
    }
    let auto_switch = crate::config::kernel_config().exec.auto_switch;

    let _ = model_catalog.refresh();
    let can_scheduler_switch = auto_switch || hinted_workload.is_some();
    let mut runtime_id = runtime_registry
        .current_runtime_id()
        .map(ToString::to_string);
    if can_scheduler_switch {
        match model_catalog.resolve_workload_target(workload) {
            Ok(Some(target)) => {
                match activate_model_target(
                    runtime_registry,
                    resource_governor,
                    session_registry,
                    storage,
                    model_catalog,
                    &target,
                ) {
                    Ok(loaded) => {
                        runtime_id = Some(loaded.runtime_id.clone());
                        log_event(
                            "scheduler_model_switch",
                            client_id,
                            None,
                            &format!(
                                "workload={:?} runtime_id={} model_id={} family={:?} backend={}",
                                workload,
                                loaded.runtime_id,
                                target
                                    .local_model_id()
                                    .or_else(|| target.remote_model_id())
                                    .unwrap_or("<external-path>"),
                                target.family(),
                                loaded.backend_id
                            ),
                        );
                    }
                    Err(e) => {
                        let response = protocol::response_protocol_err_typed(
                            client,
                            request_id,
                            ControlErrorCode::SchedulerLoadFailed,
                            protocol::schema::ERROR,
                            e.message(),
                        );
                        client.output_buffer.extend(response);
                        return None;
                    }
                }
            }
            Ok(None) => {}
            Err(e) => {
                let response = protocol::response_protocol_err_typed(
                    client,
                    request_id,
                    ControlErrorCode::SchedulerTargetFailed,
                    protocol::schema::ERROR,
                    &e.to_string(),
                );
                client.output_buffer.extend(response);
                return None;
            }
        }
    }

    if runtime_id.is_none() && runtime_registry.current_engine().is_none() {
        if let Ok(target) = model_catalog.resolve_load_target("") {
            match activate_model_target(
                runtime_registry,
                resource_governor,
                session_registry,
                storage,
                model_catalog,
                &target,
            ) {
                Ok(loaded) => {
                    runtime_id = Some(loaded.runtime_id);
                }
                Err(ModelActivationError::Busy(e)) => {
                    return Some(protocol::response_protocol_err_typed(
                        client,
                        request_id,
                        ControlErrorCode::LoadBusy,
                        protocol::schema::ERROR,
                        &e,
                    ));
                }
                Err(ModelActivationError::Failed(e)) => {
                    return Some(protocol::response_protocol_err_typed(
                        client,
                        request_id,
                        ControlErrorCode::LoadFailed,
                        protocol::schema::ERROR,
                        &e,
                    ));
                }
            }
        }
    }

    let runtime_id = runtime_id.or_else(|| {
        runtime_registry
            .current_runtime_id()
            .map(ToString::to_string)
    });

    if let Some(runtime_id) = runtime_id {
        let capability_selection = match resolve_session_capability_selection(
            requested_capability_categories,
            managed_mcp_registry,
        ) {
            Ok(selection) => selection,
            Err(err) => {
                return Some(protocol::response_protocol_err_typed(
                    client,
                    request_id,
                    ControlErrorCode::SpawnFailed,
                    protocol::schema::ERROR,
                    &err,
                ));
            }
        };
        let compiled_allowed_tools = match compile_interactive_chat_allowed_tools(
            tool_registry,
            managed_mcp_registry,
            capability_selection.as_ref(),
            requested_allowed_tools.as_deref(),
        ) {
            Ok(allowed_tools) => allowed_tools,
            Err(err) => {
                return Some(protocol::response_protocol_err_typed(
                    client,
                    request_id,
                    ControlErrorCode::SpawnFailed,
                    protocol::schema::ERROR,
                    &err,
                ));
            }
        };
        let permission_overrides = ProcessPermissionOverrides {
            trust_scope: None,
            allow_actions: None,
            allowed_tools: Some(compiled_allowed_tools),
            path_scopes: requested_path_scopes,
            path_grants: requested_path_grants,
            filesystem_boundary: requested_filesystem_boundary,
            web_boundary: requested_web_boundary,
        };
        let permission_policy = match ProcessPermissionPolicy::interactive_chat_with_overrides(
            tool_registry,
            Some(&permission_overrides),
        ) {
            Ok(policy) => policy,
            Err(err) => {
                return Some(protocol::response_protocol_err_typed(
                    client,
                    request_id,
                    ControlErrorCode::SpawnFailed,
                    protocol::schema::ERROR,
                    &err,
                ));
            }
        };
        let system_prompt = crate::agent_prompt::build_agent_system_prompt_for_process(
            tool_registry,
            ToolCaller::AgentText,
            &permission_policy,
            Some(managed_mcp_registry),
            capability_selection.as_ref(),
        );
        let pid_floor = runtime_registry.next_pid_floor();
        let spawn_result = {
            let Some(engine) = runtime_registry.engine_mut(&runtime_id) else {
                return Some(protocol::response_protocol_err_typed(
                    client,
                    request_id,
                    ControlErrorCode::NoModel,
                    protocol::schema::ERROR,
                    "No Model Loaded",
                ));
            };
            let effective_context_policy = resolved
                .context_policy
                .align_to_runtime_window_if_default(engine.effective_context_window_tokens());
            spawn_managed_process_with_session(
                &runtime_id,
                pid_floor,
                engine,
                memory,
                scheduler,
                session_registry,
                storage,
                capability_selection,
                ManagedProcessRequest {
                    prompt: prompt.clone(),
                    system_prompt: Some(system_prompt.clone()),
                    owner_id: client_id,
                    tool_caller: ToolCaller::AgentText,
                    permission_policy: Some(permission_policy.clone()),
                    workload,
                    required_backend_class: None,
                    priority: ProcessPriority::Normal,
                    lifecycle_policy: ProcessLifecyclePolicy::Interactive,
                    context_policy: Some(effective_context_policy.clone()),
                    quota_override,
                },
            )
            .map(|spawned| (spawned, effective_context_policy))
        };

        match spawn_result {
            Ok((spawned, effective_context_policy)) => {
                let session_id = spawned.session_id.clone();
                let pid = spawned.pid;
                if let Err(err) = runtime_registry.register_pid(storage, &runtime_id, pid) {
                    tracing::warn!(
                        pid,
                        runtime_id,
                        %err,
                        "EXEC: failed to register pid in runtime registry"
                    );
                }

                metrics.inc_exec_started();
                pending_events.push(KernelEvent::SessionStarted {
                    session_id: session_id.clone(),
                    pid,
                    workload: format!("{:?}", workload).to_lowercase(),
                    prompt: prompt.clone(),
                });
                pending_events.push(KernelEvent::WorkspaceChanged {
                    pid,
                    reason: "exec_started".to_string(),
                });
                pending_events.push(KernelEvent::LobbyChanged {
                    reason: "exec_started".to_string(),
                });
                log_event(
                    "process_spawn",
                    client_id,
                    Some(pid),
                    &format!("exec_started workload={:?} priority=normal", workload),
                );
                let payload = ExecStartPayload {
                    session_id,
                    pid,
                    workload: format!("{:?}", workload).to_lowercase(),
                    priority: "normal".to_string(),
                    context_strategy: effective_context_policy.strategy.label().to_string(),
                    context_window_size: effective_context_policy.window_size_tokens,
                };
                Some(protocol::response_protocol_ok(
                    client,
                    request_id,
                    "EXEC",
                    protocol::schema::EXEC,
                    &payload,
                    Some(
                        &serde_json::to_string(&payload).expect("ExecStartPayload is serializable"),
                    ),
                ))
            }
            Err(e) => Some(protocol::response_protocol_err_typed(
                client,
                request_id,
                ControlErrorCode::SpawnFailed,
                protocol::schema::ERROR,
                &e,
            )),
        }
    } else {
        Some(protocol::response_protocol_err_typed(
            client,
            request_id,
            ControlErrorCode::NoModel,
            protocol::schema::ERROR,
            "No Model Loaded",
        ))
    }
}

#[derive(Debug, Deserialize)]
struct ExecRequestPayload {
    prompt: String,
    #[serde(default)]
    max_tokens: Option<u64>,
    #[serde(default)]
    max_syscalls: Option<u64>,
    #[serde(default)]
    allowed_tools: Option<Vec<String>>,
    #[serde(default)]
    path_scopes: Option<Vec<String>>,
    #[serde(default)]
    path_grants: Option<Vec<ProcessPathGrant>>,
    #[serde(default)]
    capability_categories: Option<Vec<String>>,
    #[serde(default)]
    filesystem_boundary: Option<FilesystemBoundaryPolicy>,
    #[serde(default)]
    web_boundary: Option<WebBoundaryPolicy>,
}

struct ResolvedExecRequest {
    prompt_raw: String,
    quota_override: Option<ProcessQuota>,
    requested_allowed_tools: Option<Vec<String>>,
    requested_path_scopes: Option<Vec<String>>,
    requested_path_grants: Option<Vec<ProcessPathGrant>>,
    requested_capability_categories: Option<Vec<String>>,
    requested_filesystem_boundary: Option<FilesystemBoundaryPolicy>,
    requested_web_boundary: Option<WebBoundaryPolicy>,
}

fn parse_exec_request(payload: &[u8]) -> Result<ResolvedExecRequest, String> {
    if let Ok(parsed) = serde_json::from_slice::<ExecRequestPayload>(payload) {
        return Ok(ResolvedExecRequest {
            prompt_raw: parsed.prompt,
            quota_override: Some(ProcessQuota {
                max_tokens: parse_exec_quota_limit("max_tokens", parsed.max_tokens)?,
                max_syscalls: parse_exec_quota_limit("max_syscalls", parsed.max_syscalls)?,
            }),
            requested_allowed_tools: parsed.allowed_tools,
            requested_path_scopes: parsed.path_scopes,
            requested_path_grants: parsed.path_grants,
            requested_capability_categories: parsed.capability_categories,
            requested_filesystem_boundary: parsed.filesystem_boundary,
            requested_web_boundary: parsed.web_boundary,
        });
    }

    Ok(ResolvedExecRequest {
        prompt_raw: String::from_utf8_lossy(payload).to_string(),
        quota_override: None,
        requested_allowed_tools: None,
        requested_path_scopes: None,
        requested_path_grants: None,
        requested_capability_categories: None,
        requested_filesystem_boundary: None,
        requested_web_boundary: None,
    })
}

fn resolve_session_capability_selection(
    requested_capability_categories: Option<Vec<String>>,
    managed_mcp_registry: &crate::mcp::registry::ManagedMcpRegistry,
) -> Result<Option<SessionCapabilitySelection>, String> {
    requested_capability_categories
        .map(|categories| normalize_session_capability_selection(categories, managed_mcp_registry))
        .transpose()
}

fn parse_exec_quota_limit(label: &str, value: Option<u64>) -> Result<usize, String> {
    match value {
        None => Ok(usize::MAX),
        Some(0) => Err(format!("{label} must be greater than zero when specified")),
        Some(limit) => usize::try_from(limit)
            .map_err(|_| format!("{label} exceeds the supported platform usize range")),
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_exec_quota_limit, parse_exec_request};

    #[test]
    fn plain_text_exec_request_keeps_legacy_prompt_mode() {
        let parsed = parse_exec_request(b"scrivi un parser rust").expect("parse request");

        assert_eq!(parsed.prompt_raw, "scrivi un parser rust");
        assert!(parsed.quota_override.is_none());
    }

    #[test]
    fn json_exec_request_parses_explicit_quota_overrides() {
        let parsed = parse_exec_request(
            br#"{"prompt":"analizza questo repo","max_tokens":null,"max_syscalls":12}"#,
        )
        .expect("parse request");

        assert_eq!(parsed.prompt_raw, "analizza questo repo");
        let quota = parsed.quota_override.expect("quota override");
        assert_eq!(quota.max_tokens, usize::MAX);
        assert_eq!(quota.max_syscalls, 12);
    }

    #[test]
    fn json_exec_request_keeps_capability_categories_for_session_resolution() {
        let parsed = parse_exec_request(
            br#"{"prompt":"analizza il repository","capability_categories":["repository_hosting"]}"#,
        )
        .expect("parse request");

        assert_eq!(
            parsed.requested_capability_categories,
            Some(vec!["repository_hosting".to_string()])
        );
    }

    #[test]
    fn exec_quota_rejects_zero_when_limit_is_explicit() {
        let err = parse_exec_quota_limit("max_tokens", Some(0)).expect_err("zero must fail");
        assert!(err.contains("max_tokens"));
    }
}
