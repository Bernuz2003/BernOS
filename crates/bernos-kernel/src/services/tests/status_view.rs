use super::{
    build_artifact_list, build_global_status, build_orchestration_list, build_scheduled_job_list,
    checked_out_pid_status_response, collect_unique_pids, restored_pid_status_response,
    runtime_backend_status, StatusSnapshotDeps,
};
use crate::backend::{resolve_driver_for_model, TestOpenAIConfigOverrideGuard};
use crate::backend::{
    ContextSlotPersistence, InferenceBackend, InferenceStepRequest, InferenceStepResult,
    RuntimeModel,
};
use crate::commands::MetricsState;
use crate::config::{McpServerConfig, McpTransportConfig, McpTrustLevel, OpenAIResponsesConfig};
use crate::mcp::registry::models::{
    CapabilityBinding, ManagedMcpDiscoveredToolPreview, ManagedMcpPromptPreview,
    ManagedMcpResourcePreview, ManagedMcpServerRecord, ManagedMcpTestResult,
};
use crate::memory::NeuralMemory;
use crate::model_catalog::{ModelCatalog, RemoteModelEntry, ResolvedModelTarget};
use crate::orchestrator::{FailurePolicy, Orchestrator, TaskGraphDef, TaskNodeDef};
use crate::process::{ContextPolicy, ContextState, ContextStatusSnapshot, ContextStrategy};
use crate::prompting::PromptFamily;
use crate::resource_governor::ResourceGovernor;
use crate::runtimes::{RuntimeRegistry, RuntimeReservation};
use crate::scheduler::{CheckedOutProcessMetadata, ProcessScheduler, RestoredProcessMetadata};
use crate::services::job_scheduler::{
    JobScheduler, ScheduledJobTriggerInput, ScheduledWorkflowJobRequest,
};
use crate::session::SessionRegistry;
use crate::storage::{current_timestamp_ms, StorageService, StoredManagedMcpServerRecord};
use crate::tools::invocation::{
    default_path_grants, ProcessPermissionPolicy, ProcessTrustScope, ToolCaller,
};
use anyhow::Result;
use std::collections::HashSet;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

#[test]
fn collect_unique_pids_preserves_first_seen_order() {
    let unique = collect_unique_pids([&[1, 2, 3], &[3, 4], &[2, 5], &[]]);
    assert_eq!(unique, vec![1, 2, 3, 4, 5]);
}

struct FakeResidentBackend;

impl InferenceBackend for FakeResidentBackend {
    fn backend_id(&self) -> &'static str {
        "external-llamacpp"
    }

    fn family(&self) -> PromptFamily {
        PromptFamily::Qwen
    }

    fn generate_step(&mut self, _request: InferenceStepRequest<'_>) -> Result<InferenceStepResult> {
        panic!("generate_step should not be called in status snapshot tests");
    }

    fn duplicate_boxed(&self) -> Option<Box<dyn crate::backend::ModelBackend>> {
        None
    }
}

impl ContextSlotPersistence for FakeResidentBackend {}

#[test]
fn runtime_backend_status_reports_resident_backend_capabilities() {
    let model = RuntimeModel::from_boxed_backend(Box::new(FakeResidentBackend));

    let (backend_id, backend_class, backend_capabilities, backend_telemetry) =
        runtime_backend_status(&model);

    assert_eq!(backend_id.as_deref(), Some("external-llamacpp"));
    assert_eq!(backend_class.as_deref(), Some("resident_local"));
    assert_eq!(
        backend_capabilities
            .as_ref()
            .map(|capabilities| capabilities.persistent_slots),
        Some(true)
    );
    assert_eq!(
        backend_capabilities
            .as_ref()
            .map(|capabilities| capabilities.resident_kv),
        Some(true)
    );
    assert_eq!(backend_telemetry, None);
}

#[test]
fn checked_out_status_preserves_backend_slot_metadata() {
    let policy = ContextPolicy::new(ContextStrategy::SlidingWindow, 256, 256, 128, 4);
    let context = ContextStatusSnapshot::from_parts(&policy, &ContextState::default());
    let response = checked_out_pid_status_response(
        "sess-test-000042".to_string(),
        42,
        None,
        None,
        &CheckedOutProcessMetadata {
            owner_id: 7,
            tool_caller: ToolCaller::AgentSupervisor,
            permission_policy: test_permissions(),
            state: "InFlight".to_string(),
            checked_out_at: Instant::now(),
            token_count: 128,
            tokens: vec![1, 2, 3],
            index_pos: 64,
            turn_start_index: 32,
            max_tokens: 512,
            context_slot_id: Some(9),
            resident_slot_policy: Some("park_and_resume".to_string()),
            resident_slot_state: Some("allocated".to_string()),
            resident_slot_snapshot_path: Some("workspace/swap/pid_42_slot_9.swap".to_string()),
            backend_id: Some("external-llamacpp".to_string()),
            backend_class: Some("resident_local".to_string()),
            backend_capabilities: Some(crate::backend::BackendCapabilities {
                resident_kv: true,
                persistent_slots: true,
                save_restore_slots: true,
                prompt_cache_reuse: true,
                streaming_generation: false,
                structured_output: false,
                cancel_generation: false,
                memory_telemetry: false,
                tool_pause_resume: true,
                context_compaction_reset: true,
                parallel_sessions: true,
            }),
            prompt_text: "User: test".to_string(),
            resident_prompt_checkpoint_bytes: 8,
            context_policy: policy.clone(),
            context_state: ContextState::default(),
            context,
            pending_human_request: None,
            pending_capability_request: None,
            termination_reason: None,
        },
    );

    assert_eq!(response.context_slot_id, Some(9));
    assert_eq!(
        response.resident_slot_policy.as_deref(),
        Some("park_and_resume")
    );
    assert_eq!(response.resident_slot_state.as_deref(), Some("allocated"));
    assert_eq!(
        response.resident_slot_snapshot_path.as_deref(),
        Some("workspace/swap/pid_42_slot_9.swap")
    );
    assert_eq!(response.backend_id.as_deref(), Some("external-llamacpp"));
    assert_eq!(response.backend_class.as_deref(), Some("resident_local"));
    assert_eq!(
        response
            .backend_capabilities
            .as_ref()
            .map(|capabilities| capabilities.save_restore_slots),
        Some(true)
    );
    assert_eq!(response.tool_caller, "agent_supervisor");
    assert_eq!(response.permissions.trust_scope, "interactive_chat");
}

#[test]
fn restored_status_can_surface_absent_backend_slot_metadata() {
    let response = restored_pid_status_response(
        "sess-test-000077".to_string(),
        77,
        None,
        &RestoredProcessMetadata {
            owner_id: 3,
            tool_caller: ToolCaller::AgentText,
            permission_policy: test_permissions(),
            state: "Restored".to_string(),
            token_count: 32,
            max_tokens: 256,
            context_slot_id: None,
            resident_slot_policy: None,
            resident_slot_state: None,
            resident_slot_snapshot_path: None,
            backend_id: None,
            backend_class: None,
            backend_capabilities: None,
            context_policy: ContextPolicy::new(ContextStrategy::Summarize, 512, 384, 192, 4),
            context_state: ContextState::default(),
            pending_human_request: None,
            pending_capability_request: None,
        },
    );

    assert_eq!(response.context_slot_id, None);
    assert_eq!(response.resident_slot_state, None);
    assert_eq!(response.resident_slot_snapshot_path, None);
    assert_eq!(response.backend_id, None);
    assert_eq!(response.backend_class, None);
    assert_eq!(response.backend_capabilities, None);
    assert_eq!(response.tool_caller, "agent_text");
    assert_eq!(response.permissions.path_scopes, vec![".".to_string()]);
}

fn test_openai_config() -> OpenAIResponsesConfig {
    OpenAIResponsesConfig {
        endpoint: "http://127.0.0.1:19090/v1".to_string(),
        api_key: "test-key".to_string(),
        default_model: "gpt-4.1-mini".to_string(),
        timeout_ms: 5_000,
        max_request_bytes: 256 * 1024,
        max_response_bytes: 256 * 1024,
        stream: true,
        tokenizer_path: None,
        input_price_usd_per_mtok: 1.0,
        output_price_usd_per_mtok: 2.0,
        http_referer: String::new(),
        app_title: String::new(),
    }
}

#[test]
fn global_status_surfaces_cloud_backend_metadata_for_lobby() {
    let _openai = TestOpenAIConfigOverrideGuard::set(test_openai_config());
    let driver_resolution =
        resolve_driver_for_model(PromptFamily::Unknown, None, Some("openai-responses"))
            .expect("resolve openai backend");
    let target = ResolvedModelTarget::remote(
        "openai-responses",
        "OpenAI",
        "openai-responses",
        "gpt-4.1-mini",
        RemoteModelEntry {
            id: "gpt-4.1-mini".to_string(),
            label: "GPT-4.1 mini".to_string(),
            context_window_tokens: None,
            max_output_tokens: None,
            supports_structured_output: true,
            input_price_usd_per_mtok: None,
            output_price_usd_per_mtok: None,
        },
        test_openai_config().into(),
        None,
        driver_resolution,
    );
    let memory = NeuralMemory::new().expect("memory init");
    let model_catalog =
        ModelCatalog::discover(crate::config::kernel_config().paths.models_dir.clone())
            .expect("discover model catalog");
    let scheduler = ProcessScheduler::new();
    let job_scheduler = JobScheduler::new();
    let orchestrator = Orchestrator::new();
    let in_flight = HashSet::new();
    let metrics = MetricsState::new();
    let session_registry = fresh_session_registry();
    let (mut runtime_storage, mut runtime_registry, resource_governor) = fresh_runtime_registry();
    let managed_mcp_registry = fresh_managed_mcp_registry(&mut runtime_storage);
    runtime_registry
        .activate_target(&mut runtime_storage, &target, RuntimeReservation::default())
        .expect("activate runtime");

    let status = build_global_status(&StatusSnapshotDeps {
        memory: &memory,
        runtime_registry: &runtime_registry,
        resource_governor: &resource_governor,
        model_catalog: &model_catalog,
        scheduler: &scheduler,
        job_scheduler: &job_scheduler,
        orchestrator: &orchestrator,
        in_flight: &in_flight,
        metrics: &metrics,
        session_registry: &session_registry,
        storage: &runtime_storage,
        mcp_runtime_manager: None,
        managed_mcp_registry: &managed_mcp_registry,
    });

    assert!(status.model.loaded);
    assert_eq!(status.model.loaded_model_id, "gpt-4.1-mini");
    assert_eq!(
        status.model.loaded_target_kind.as_deref(),
        Some("remote_provider")
    );
    assert_eq!(
        status.model.loaded_provider_id.as_deref(),
        Some("openai-responses")
    );
    assert_eq!(
        status.model.loaded_remote_model_id.as_deref(),
        Some("gpt-4.1-mini")
    );
    assert_eq!(
        status.model.loaded_backend.as_deref(),
        Some("openai-responses")
    );
    assert_eq!(
        status.model.loaded_backend_class.as_deref(),
        Some("remote_stateless")
    );
    assert_eq!(
        status
            .model
            .loaded_backend_capabilities
            .as_ref()
            .map(|capabilities| capabilities.resident_kv),
        Some(false)
    );
    assert_eq!(
        status
            .model
            .loaded_remote_model
            .as_ref()
            .map(|model| model.model_id.as_str()),
        Some("gpt-4.1-mini")
    );
    assert!(status.model.loaded_backend_telemetry.is_some());
    assert_eq!(status.model.runtime_instances.len(), 1);
    assert!(status.model.resource_governor.is_some());
    assert_eq!(
        status.model.runtime_instances[0].backend_id,
        "openai-responses"
    );
}

#[test]
fn global_status_surfaces_managed_mcp_registry_details_for_settings_page() {
    let memory = NeuralMemory::new().expect("memory init");
    let model_catalog =
        ModelCatalog::discover(crate::config::kernel_config().paths.models_dir.clone())
            .expect("discover model catalog");
    let scheduler = ProcessScheduler::new();
    let job_scheduler = JobScheduler::new();
    let orchestrator = Orchestrator::new();
    let in_flight = HashSet::new();
    let metrics = MetricsState::new();
    let session_registry = fresh_session_registry();
    let (mut runtime_storage, runtime_registry, resource_governor) = fresh_runtime_registry();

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
            args: vec!["@modelcontextprotocol/server-github".to_string()],
            cwd: None,
            env: Default::default(),
            timeout_ms: 2_000,
        },
    };
    let mut managed_mcp_registry =
        crate::mcp::registry::ManagedMcpRegistry::load(&mut runtime_storage, &[legacy])
            .expect("load managed mcp registry");
    managed_mcp_registry
        .update_server(&mut runtime_storage, "github-main", |record| {
            record.description = Some("Managed GitHub MCP".to_string());
            record.last_test_result = Some(
                ManagedMcpTestResult::success(99, 0, 0, 0, Some(5)).with_preview(
                    vec![ManagedMcpDiscoveredToolPreview {
                        bernos_tool_name: "github.repo_read".to_string(),
                        target_name: "repo_read".to_string(),
                        title: Some("Repository Read".to_string()),
                        description: "Read repository metadata.".to_string(),
                        dangerous: false,
                        default_allowlisted: true,
                        approval_required: true,
                        read_only_hint: true,
                        destructive_hint: false,
                        idempotent_hint: true,
                        open_world_hint: true,
                    }],
                    vec![ManagedMcpPromptPreview {
                        name: "repository-summary".to_string(),
                        title: Some("Repository Summary".to_string()),
                        description: Some("Summarize repository metadata.".to_string()),
                    }],
                    vec![ManagedMcpResourcePreview {
                        name: "repository-readme".to_string(),
                        title: Some("README".to_string()),
                        uri: "mcp://github/readme".to_string(),
                        description: Some("Repository README".to_string()),
                        mime_type: Some("text/markdown".to_string()),
                    }],
                ),
            );
            record.capability_bindings = vec![CapabilityBinding {
                category: "repository_hosting".to_string(),
                preview_label: Some("Repository Hosting".to_string()),
                tool_subset: vec!["repo_read".to_string()],
            }];
            Ok(())
        })
        .expect("update managed record");

    let status = build_global_status(&StatusSnapshotDeps {
        memory: &memory,
        runtime_registry: &runtime_registry,
        resource_governor: &resource_governor,
        model_catalog: &model_catalog,
        scheduler: &scheduler,
        job_scheduler: &job_scheduler,
        orchestrator: &orchestrator,
        in_flight: &in_flight,
        metrics: &metrics,
        session_registry: &session_registry,
        storage: &runtime_storage,
        mcp_runtime_manager: None,
        managed_mcp_registry: &managed_mcp_registry,
    });

    let mcp = status.mcp.expect("mcp status");
    assert_eq!(mcp.managed_servers.len(), 1);
    let server = &mcp.managed_servers[0];
    assert_eq!(server.server_id, "github-main");
    assert_eq!(server.display_name, "GitHub");
    assert_eq!(server.description.as_deref(), Some("Managed GitHub MCP"));
    assert_eq!(server.default_global_state, "globally_enabled");
    assert_eq!(server.trust_policy, "trusted");
    assert!(server.default_allowlisted);
    assert_eq!(
        server.last_test_result.as_ref().map(|result| (
            result.reachable,
            result.tool_count,
            result.latency_ms,
            result.discovered_tools.len(),
            result.prompts.len(),
            result.resources.len()
        )),
        Some((true, 1, Some(5), 1, 1, 1))
    );
    assert!(matches!(
        &server.transport,
        bernos_control_models::ManagedMcpTransportConfigView::Stdio {
            command,
            timeout_ms,
            ..
        } if command == "npx" && *timeout_ms == 2_000
    ));
    assert_eq!(mcp.catalog_providers.len(), 2);
    assert_eq!(mcp.available_capability_categories.len(), 1);
    assert_eq!(
        mcp.available_capability_categories[0].category,
        "repository_hosting"
    );
}

#[test]
fn mcp_status_defaults_missing_preview_arrays_for_legacy_managed_test_records() {
    let memory = NeuralMemory::new().expect("memory init");
    let model_catalog =
        ModelCatalog::discover(crate::config::kernel_config().paths.models_dir.clone())
            .expect("discover model catalog");
    let scheduler = ProcessScheduler::new();
    let job_scheduler = JobScheduler::new();
    let orchestrator = Orchestrator::new();
    let in_flight = HashSet::new();
    let metrics = MetricsState::new();
    let session_registry = fresh_session_registry();
    let (mut runtime_storage, runtime_registry, resource_governor) = fresh_runtime_registry();

    let legacy = McpServerConfig {
        id: "filesystem".to_string(),
        label: Some("Filesystem".to_string()),
        enabled: true,
        capability_categories: Vec::new(),
        tool_prefix: Some("fs".to_string()),
        exposed_tools: vec!["read_file".to_string()],
        default_allowlisted: true,
        approval_required: false,
        roots_enabled: true,
        trust_level: McpTrustLevel::Trusted,
        transport: McpTransportConfig::Stdio {
            command: "npx".to_string(),
            args: vec!["@modelcontextprotocol/server-filesystem".to_string()],
            cwd: None,
            env: Default::default(),
            timeout_ms: 2_000,
        },
    };
    let now_ms = current_timestamp_ms();
    let mut legacy_record = ManagedMcpServerRecord::from_config_seed(&legacy, now_ms);
    legacy_record.last_test_result = Some(ManagedMcpTestResult::success(42, 1, 0, 0, Some(7)));
    let mut legacy_value = serde_json::to_value(&legacy_record).expect("serialize legacy record");
    let last_test_result = legacy_value
        .get_mut("last_test_result")
        .and_then(serde_json::Value::as_object_mut)
        .expect("legacy last test result");
    last_test_result.remove("discovered_tools");
    last_test_result.remove("prompts");
    last_test_result.remove("resources");
    runtime_storage
        .upsert_managed_mcp_server(&StoredManagedMcpServerRecord {
            server_id: legacy_record.server_id.clone(),
            source_kind: legacy_record.source_kind.as_str().to_string(),
            provider_id: legacy_record.provider_id.clone(),
            package_ref: legacy_record.package_ref.clone(),
            display_name: legacy_record.display_name.clone(),
            default_global_state: legacy_record.default_global_state.as_str().to_string(),
            discovery_status: legacy_record.discovery_status.as_str().to_string(),
            record_json: serde_json::to_string(&legacy_value).expect("serialize legacy json"),
            created_at_ms: legacy_record.created_at_ms,
            updated_at_ms: legacy_record.updated_at_ms,
        })
        .expect("store legacy managed MCP record");
    let managed_mcp_registry =
        crate::mcp::registry::ManagedMcpRegistry::load(&mut runtime_storage, &[])
            .expect("load managed registry");

    let status = build_global_status(&StatusSnapshotDeps {
        memory: &memory,
        runtime_registry: &runtime_registry,
        resource_governor: &resource_governor,
        model_catalog: &model_catalog,
        scheduler: &scheduler,
        job_scheduler: &job_scheduler,
        orchestrator: &orchestrator,
        in_flight: &in_flight,
        metrics: &metrics,
        session_registry: &session_registry,
        storage: &runtime_storage,
        mcp_runtime_manager: None,
        managed_mcp_registry: &managed_mcp_registry,
    });

    let mcp = status.mcp.expect("mcp status");
    assert_eq!(mcp.managed_servers.len(), 1);
    assert_eq!(mcp.available_capability_categories.len(), 1);
    assert_eq!(
        mcp.available_capability_categories[0].category,
        "filesystem_extension"
    );
    let last_test_result = mcp.managed_servers[0]
        .last_test_result
        .as_ref()
        .expect("legacy last test result");
    assert!(last_test_result.discovered_tools.is_empty());
    assert!(last_test_result.prompts.is_empty());
    assert!(last_test_result.resources.is_empty());
}

#[test]
fn orchestration_list_returns_active_orchestrations() {
    let memory = NeuralMemory::new().expect("memory init");
    let model_catalog =
        ModelCatalog::discover(crate::config::kernel_config().paths.models_dir.clone())
            .expect("discover model catalog");
    let scheduler = ProcessScheduler::new();
    let job_scheduler = JobScheduler::new();
    let mut orchestrator = Orchestrator::new();
    let in_flight = HashSet::new();
    let metrics = MetricsState::new();
    let session_registry = fresh_session_registry();
    let (mut runtime_storage, runtime_registry, resource_governor) = fresh_runtime_registry();
    let managed_mcp_registry = fresh_managed_mcp_registry(&mut runtime_storage);

    let (orch_id, _) = orchestrator
        .register(sample_workflow_graph(), 11)
        .expect("register orchestration");

    let response = build_orchestration_list(&StatusSnapshotDeps {
        memory: &memory,
        runtime_registry: &runtime_registry,
        resource_governor: &resource_governor,
        model_catalog: &model_catalog,
        scheduler: &scheduler,
        job_scheduler: &job_scheduler,
        orchestrator: &orchestrator,
        in_flight: &in_flight,
        metrics: &metrics,
        session_registry: &session_registry,
        storage: &runtime_storage,
        mcp_runtime_manager: None,
        managed_mcp_registry: &managed_mcp_registry,
    });

    assert_eq!(response.orchestrations.len(), 1);
    assert_eq!(response.orchestrations[0].orchestration_id, orch_id);
    assert_eq!(response.orchestrations[0].total, 2);
    assert_eq!(response.orchestrations[0].pending, 2);
}

#[test]
fn scheduled_job_list_surfaces_scheduled_workflow_jobs() {
    let memory = NeuralMemory::new().expect("memory init");
    let model_catalog =
        ModelCatalog::discover(crate::config::kernel_config().paths.models_dir.clone())
            .expect("discover model catalog");
    let scheduler = ProcessScheduler::new();
    let mut job_scheduler = JobScheduler::new();
    let orchestrator = Orchestrator::new();
    let in_flight = HashSet::new();
    let metrics = MetricsState::new();
    let session_registry = fresh_session_registry();
    let (mut runtime_storage, runtime_registry, resource_governor) = fresh_runtime_registry();
    let managed_mcp_registry = fresh_managed_mcp_registry(&mut runtime_storage);

    let workflow_payload = sample_workflow_json();
    let workflow =
        serde_json::from_str::<TaskGraphDef>(&workflow_payload).expect("parse sample workflow");
    let now_ms = current_timestamp_ms();
    job_scheduler
        .schedule_workflow_job(
            &mut runtime_storage,
            ScheduledWorkflowJobRequest {
                name: "nightly-review".to_string(),
                workflow,
                workflow_payload,
                trigger: ScheduledJobTriggerInput::At {
                    at_ms: now_ms + 60_000,
                },
                timeout_ms: Some(30_000),
                max_retries: Some(2),
                backoff_ms: Some(5_000),
                enabled: true,
            },
        )
        .expect("schedule workflow job");

    let response = build_scheduled_job_list(&StatusSnapshotDeps {
        memory: &memory,
        runtime_registry: &runtime_registry,
        resource_governor: &resource_governor,
        model_catalog: &model_catalog,
        scheduler: &scheduler,
        job_scheduler: &job_scheduler,
        orchestrator: &orchestrator,
        in_flight: &in_flight,
        metrics: &metrics,
        session_registry: &session_registry,
        storage: &runtime_storage,
        mcp_runtime_manager: None,
        managed_mcp_registry: &managed_mcp_registry,
    });

    assert_eq!(response.jobs.len(), 1);
    assert_eq!(response.jobs[0].name, "nightly-review");
    assert_eq!(response.jobs[0].target_kind, "workflow");
    assert_eq!(response.jobs[0].trigger_kind, "at");
}

#[test]
fn artifact_list_filters_by_task_and_rejects_missing_orchestrations() {
    let memory = NeuralMemory::new().expect("memory init");
    let model_catalog =
        ModelCatalog::discover(crate::config::kernel_config().paths.models_dir.clone())
            .expect("discover model catalog");
    let scheduler = ProcessScheduler::new();
    let job_scheduler = JobScheduler::new();
    let mut orchestrator = Orchestrator::new();
    let in_flight = HashSet::new();
    let metrics = MetricsState::new();
    let session_registry = fresh_session_registry();
    let (mut runtime_storage, runtime_registry, resource_governor) = fresh_runtime_registry();
    let managed_mcp_registry = fresh_managed_mcp_registry(&mut runtime_storage);

    let (orch_id, _) = orchestrator
        .register(sample_workflow_graph(), 29)
        .expect("register orchestration");
    runtime_storage
        .begin_workflow_task_attempt(orch_id, "plan", 1, None, None, 1_000, &[])
        .expect("begin plan attempt");
    runtime_storage
        .finalize_workflow_task_attempt(
            orch_id,
            "plan",
            1,
            "completed",
            None,
            Some("model_stop"),
            "plan output",
            false,
            1_100,
        )
        .expect("finalize plan attempt");
    runtime_storage
        .begin_workflow_task_attempt(orch_id, "draft", 1, None, None, 1_200, &[])
        .expect("begin draft attempt");
    runtime_storage
        .finalize_workflow_task_attempt(
            orch_id,
            "draft",
            1,
            "completed",
            None,
            Some("model_stop"),
            "draft output",
            false,
            1_300,
        )
        .expect("finalize draft attempt");

    let deps = StatusSnapshotDeps {
        memory: &memory,
        runtime_registry: &runtime_registry,
        resource_governor: &resource_governor,
        model_catalog: &model_catalog,
        scheduler: &scheduler,
        job_scheduler: &job_scheduler,
        orchestrator: &orchestrator,
        in_flight: &in_flight,
        metrics: &metrics,
        session_registry: &session_registry,
        storage: &runtime_storage,
        mcp_runtime_manager: None,
        managed_mcp_registry: &managed_mcp_registry,
    };

    let filtered = build_artifact_list(&deps, orch_id, Some("draft")).expect("artifact list");
    assert_eq!(filtered.orchestration_id, orch_id);
    assert_eq!(filtered.task.as_deref(), Some("draft"));
    assert_eq!(filtered.artifacts.len(), 1);
    assert_eq!(filtered.artifacts[0].task, "draft");

    assert!(build_artifact_list(&deps, orch_id + 999, None).is_none());
}

fn fresh_session_registry() -> SessionRegistry {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time")
        .as_nanos();
    let db_path = std::env::temp_dir().join(format!("bernos-status-snapshot-{unique}.db"));
    let mut storage = StorageService::open(&db_path).expect("open session registry storage");
    let boot = storage
        .record_kernel_boot("status-snapshot-test")
        .expect("record status snapshot boot");
    SessionRegistry::load(&mut storage, boot.boot_id).expect("load session registry")
}

fn test_permissions() -> ProcessPermissionPolicy {
    ProcessPermissionPolicy {
        trust_scope: ProcessTrustScope::InteractiveChat,
        actions_allowed: false,
        allowed_tools: vec!["read_file".to_string()],
        path_grants: default_path_grants(),
        path_scopes: vec![".".to_string()],
        filesystem_boundary: Default::default(),
        web_boundary: Default::default(),
    }
}

fn fresh_runtime_registry() -> (StorageService, RuntimeRegistry, ResourceGovernor) {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time")
        .as_nanos();
    let db_path = std::env::temp_dir().join(format!("bernos-runtime-snapshot-{unique}.db"));
    let mut storage = StorageService::open(&db_path).expect("open runtime registry storage");
    let registry = RuntimeRegistry::load(&mut storage).expect("load runtime registry");
    let governor = ResourceGovernor::load(
        &mut storage,
        crate::config::ResourceGovernorConfig::default(),
    )
    .expect("load resource governor");
    (storage, registry, governor)
}

fn fresh_managed_mcp_registry(
    storage: &mut StorageService,
) -> crate::mcp::registry::ManagedMcpRegistry {
    crate::mcp::registry::ManagedMcpRegistry::load(storage, &[]).expect("load managed mcp registry")
}

fn sample_workflow_json() -> String {
    r#"{
        "failure_policy": "fail_fast",
        "tasks": [
            {
                "id": "plan",
                "role": "planner",
                "prompt": "Produce a plan",
                "deps": []
            },
            {
                "id": "draft",
                "role": "writer",
                "prompt": "Write the draft",
                "deps": ["plan"]
            }
        ]
    }"#
    .to_string()
}

fn sample_workflow_graph() -> TaskGraphDef {
    TaskGraphDef {
        tasks: vec![
            TaskNodeDef {
                id: "plan".to_string(),
                role: Some("planner".to_string()),
                prompt: "Produce a plan".to_string(),
                workload: None,
                backend_class: None,
                context_strategy: None,
                context_window_size: None,
                context_trigger_tokens: None,
                context_target_tokens: None,
                context_retrieve_top_k: None,
                trust_scope: None,
                allow_actions: None,
                allowed_tools: None,
                path_scopes: None,
                path_grants: None,
                deps: Vec::new(),
            },
            TaskNodeDef {
                id: "draft".to_string(),
                role: Some("writer".to_string()),
                prompt: "Write the draft".to_string(),
                workload: None,
                backend_class: None,
                context_strategy: None,
                context_window_size: None,
                context_trigger_tokens: None,
                context_target_tokens: None,
                context_retrieve_top_k: None,
                trust_scope: None,
                allow_actions: None,
                allowed_tools: None,
                path_scopes: None,
                path_grants: None,
                deps: vec!["plan".to_string()],
            },
        ],
        failure_policy: FailurePolicy::FailFast,
    }
}
