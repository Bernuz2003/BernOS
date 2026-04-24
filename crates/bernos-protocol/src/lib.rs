use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const MAX_CONTENT_LENGTH: usize = 8 * 1024 * 1024;
pub const PROTOCOL_VERSION_V1: &str = "v1";

pub mod schema {
    pub const AUTH: &str = "bernos.control.auth.v1";
    pub const BACKEND_DIAG: &str = "bernos.control.backend_diag.v1";
    pub const CHECKPOINT: &str = "bernos.control.checkpoint.v1";
    pub const COREDUMP: &str = "bernos.control.coredump.v1";
    pub const COREDUMP_INFO: &str = "bernos.control.coredump_info.v1";
    pub const REPLAY_COREDUMP: &str = "bernos.control.replay_coredump.v1";
    pub const CONTINUE_OUTPUT: &str = "bernos.control.continue_output.v1";
    pub const DELETE_JOB: &str = "bernos.control.delete_job.v1";
    pub const DELETE_ORCHESTRATION: &str = "bernos.control.delete_orchestration.v1";
    pub const CREATE_MANAGED_MCP_SERVER: &str = "bernos.control.create_managed_mcp_server.v1";
    pub const EXEC: &str = "bernos.control.exec.v1";
    pub const ERROR: &str = "bernos.control.error.v1";
    pub const GET_GEN: &str = "bernos.control.get_gen.v1";
    pub const GET_QUOTA: &str = "bernos.control.get_quota.v1";
    pub const HELLO: &str = "bernos.control.hello.v1";
    pub const IMPORT_MCP_CATALOG_SERVER: &str = "bernos.control.import_mcp_catalog_server.v1";
    pub const KILL: &str = "bernos.control.kill.v1";
    pub const LIST_MCP_CATALOG_PROVIDERS: &str = "bernos.control.list_mcp_catalog_providers.v1";
    pub const LIST_JOBS: &str = "bernos.control.list_jobs.v1";
    pub const LIST_MODELS: &str = "bernos.control.list_models.v1";
    pub const LIST_ORCHESTRATIONS: &str = "bernos.control.list_orchestrations.v1";
    pub const LIST_ARTIFACTS: &str = "bernos.control.list_artifacts.v1";
    pub const LIST_COREDUMPS: &str = "bernos.control.list_coredumps.v1";
    pub const LIST_TOOLS: &str = "bernos.control.list_tools.v1";
    pub const LOAD: &str = "bernos.control.load.v1";
    pub const RELOAD_MCP_RUNTIME: &str = "bernos.control.reload_mcp_runtime.v1";
    pub const MEMORY_WRITE: &str = "bernos.control.memw.v1";
    pub const MODEL_INFO: &str = "bernos.control.model_info.v1";
    pub const ORCHESTRATE: &str = "bernos.control.orchestrate.v1";
    pub const ORCHESTRATION_STATUS: &str = "bernos.control.orchestration_status.v1";
    pub const ORCH_STATUS: &str = ORCHESTRATION_STATUS;
    pub const PATCH_MANAGED_MCP_SERVER: &str = "bernos.control.patch_managed_mcp_server.v1";
    pub const PID_STATUS: &str = "bernos.control.pid_status.v1";
    pub const PING: &str = "bernos.control.ping.v1";
    pub const REGISTER_TOOL: &str = "bernos.control.register_tool.v1";
    pub const RETRY_TASK: &str = "bernos.control.retry_task.v1";
    pub const RESTORE: &str = "bernos.control.restore.v1";
    pub const RESUME_SESSION: &str = "bernos.control.resume_session.v1";
    pub const REMOVE_MANAGED_MCP_SERVER: &str = "bernos.control.remove_managed_mcp_server.v1";
    pub const SCHEDULE_JOB: &str = "bernos.control.schedule_job.v1";
    pub const SEND_INPUT: &str = "bernos.control.send_input.v1";
    pub const SELECT_MODEL: &str = "bernos.control.select_model.v1";
    pub const SET_GEN: &str = "bernos.control.set_gen.v1";
    pub const SET_JOB_ENABLED: &str = "bernos.control.set_job_enabled.v1";
    pub const SET_PRIORITY: &str = "bernos.control.set_priority.v1";
    pub const SET_QUOTA: &str = "bernos.control.set_quota.v1";
    pub const SEARCH_MCP_CATALOG: &str = "bernos.control.search_mcp_catalog.v1";
    pub const SHUTDOWN: &str = "bernos.control.shutdown.v1";
    pub const STOP_OUTPUT: &str = "bernos.control.stop_output.v1";
    pub const STATUS: &str = "bernos.control.status.v1";
    pub const STOP_ORCHESTRATION: &str = "bernos.control.stop_orchestration.v1";
    pub const SUBSCRIBE: &str = "bernos.control.subscribe.v1";
    pub const TERM: &str = "bernos.control.term.v1";
    pub const TEST_MANAGED_MCP_SERVER: &str = "bernos.control.test_managed_mcp_server.v1";
    pub const TOOL_INFO: &str = "bernos.control.tool_info.v1";
    pub const UNREGISTER_TOOL: &str = "bernos.control.unregister_tool.v1";
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ControlErrorCode {
    ArtifactListInvalid,
    AuthFailed,
    AuthRequired,
    BackendDiag,
    CapabilityRequired,
    CheckpointFailed,
    CoreDumpFailed,
    CoreDumpInfoInvalid,
    CoreDumpInvalid,
    CoreDumpNotFound,
    CoreDumpReplayFailed,
    CoreDumpReplayInvalid,
    CreateManagedMcpServerFailed,
    CreateManagedMcpServerInvalid,
    DriverUnresolved,
    Generic,
    GetQuotaInvalid,
    ImportMcpCatalogServerFailed,
    ImportMcpCatalogServerInvalid,
    InFlight,
    ContinueOutputInvalid,
    DeleteJobInvalid,
    DeleteOrchestrationInvalid,
    InvalidPid,
    InvalidSessionState,
    InvalidToolName,
    InvalidToolRegistration,
    InvalidToolUnregistration,
    LoadBusy,
    LoadFailed,
    ListMcpCatalogProvidersInvalid,
    ListJobsInvalid,
    ListCoreDumpsInvalid,
    ListOrchestrationsInvalid,
    MemwFailed,
    MemwInvalid,
    MissingModelId,
    MissingPid,
    MissingPrompt,
    MissingToolName,
    McpAdminForbidden,
    ModelNotFound,
    ModelSelector,
    NoModel,
    OrchNotFound,
    OrchestrateInvalid,
    OrchestrateJson,
    OrchestrationStatusInvalid,
    PatchManagedMcpServerFailed,
    PatchManagedMcpServerInvalid,
    RemoveManagedMcpServerFailed,
    RemoveManagedMcpServerInvalid,
    RetryTaskInvalid,
    PidNotFound,
    ProtocolSerialize,
    RegisterToolFailed,
    RestoreBusy,
    RestoreFailed,
    ReloadMcpRuntimeFailed,
    ReloadMcpRuntimeInvalid,
    ResumeSessionInvalid,
    ScheduleJobInvalid,
    SchedulerLoadFailed,
    SchedulerTargetFailed,
    SearchMcpCatalogFailed,
    SearchMcpCatalogInvalid,
    SendInputInvalid,
    SetJobEnabledInvalid,
    SetPriorityInvalid,
    SetQuotaInvalid,
    SetGenInvalid,
    SpawnFailed,
    StatusInvalid,
    StopOutputInvalid,
    StopOrchestrationInvalid,
    TestManagedMcpServerFailed,
    TestManagedMcpServerInvalid,
    ToolNotFound,
    ToolRegistryMutationForbidden,
    UnregisterToolFailed,
}

impl ControlErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ArtifactListInvalid => "ARTIFACT_LIST_INVALID",
            Self::AuthFailed => "AUTH_FAILED",
            Self::AuthRequired => "AUTH_REQUIRED",
            Self::BackendDiag => "BACKEND_DIAG",
            Self::CapabilityRequired => "CAPABILITY_REQUIRED",
            Self::CheckpointFailed => "CHECKPOINT_FAILED",
            Self::CoreDumpFailed => "COREDUMP_FAILED",
            Self::CoreDumpInfoInvalid => "COREDUMP_INFO_INVALID",
            Self::CoreDumpInvalid => "COREDUMP_INVALID",
            Self::CoreDumpNotFound => "COREDUMP_NOT_FOUND",
            Self::CoreDumpReplayFailed => "COREDUMP_REPLAY_FAILED",
            Self::CoreDumpReplayInvalid => "COREDUMP_REPLAY_INVALID",
            Self::CreateManagedMcpServerFailed => "CREATE_MANAGED_MCP_SERVER_FAILED",
            Self::CreateManagedMcpServerInvalid => "CREATE_MANAGED_MCP_SERVER_INVALID",
            Self::DriverUnresolved => "DRIVER_UNRESOLVED",
            Self::Generic => "GENERIC",
            Self::GetQuotaInvalid => "GET_QUOTA_INVALID",
            Self::ImportMcpCatalogServerFailed => "IMPORT_MCP_CATALOG_SERVER_FAILED",
            Self::ImportMcpCatalogServerInvalid => "IMPORT_MCP_CATALOG_SERVER_INVALID",
            Self::InFlight => "IN_FLIGHT",
            Self::ContinueOutputInvalid => "CONTINUE_OUTPUT_INVALID",
            Self::DeleteJobInvalid => "DELETE_JOB_INVALID",
            Self::DeleteOrchestrationInvalid => "DELETE_ORCHESTRATION_INVALID",
            Self::InvalidPid => "INVALID_PID",
            Self::InvalidSessionState => "INVALID_SESSION_STATE",
            Self::InvalidToolName => "INVALID_TOOL_NAME",
            Self::InvalidToolRegistration => "INVALID_TOOL_REGISTRATION",
            Self::InvalidToolUnregistration => "INVALID_TOOL_UNREGISTRATION",
            Self::LoadBusy => "LOAD_BUSY",
            Self::LoadFailed => "LOAD_FAILED",
            Self::ListMcpCatalogProvidersInvalid => "LIST_MCP_CATALOG_PROVIDERS_INVALID",
            Self::ListJobsInvalid => "LIST_JOBS_INVALID",
            Self::ListCoreDumpsInvalid => "LIST_COREDUMPS_INVALID",
            Self::ListOrchestrationsInvalid => "LIST_ORCHESTRATIONS_INVALID",
            Self::MemwFailed => "MEMW_FAILED",
            Self::MemwInvalid => "MEMW_INVALID",
            Self::MissingModelId => "MISSING_MODEL_ID",
            Self::MissingPid => "MISSING_PID",
            Self::MissingPrompt => "MISSING_PROMPT",
            Self::MissingToolName => "MISSING_TOOL_NAME",
            Self::McpAdminForbidden => "MCP_ADMIN_FORBIDDEN",
            Self::ModelNotFound => "MODEL_NOT_FOUND",
            Self::ModelSelector => "MODEL_SELECTOR",
            Self::NoModel => "NO_MODEL",
            Self::OrchNotFound => "ORCH_NOT_FOUND",
            Self::OrchestrateInvalid => "ORCHESTRATE_INVALID",
            Self::OrchestrateJson => "ORCHESTRATE_JSON",
            Self::OrchestrationStatusInvalid => "ORCHESTRATION_STATUS_INVALID",
            Self::PatchManagedMcpServerFailed => "PATCH_MANAGED_MCP_SERVER_FAILED",
            Self::PatchManagedMcpServerInvalid => "PATCH_MANAGED_MCP_SERVER_INVALID",
            Self::RemoveManagedMcpServerFailed => "REMOVE_MANAGED_MCP_SERVER_FAILED",
            Self::RemoveManagedMcpServerInvalid => "REMOVE_MANAGED_MCP_SERVER_INVALID",
            Self::RetryTaskInvalid => "RETRY_TASK_INVALID",
            Self::PidNotFound => "PID_NOT_FOUND",
            Self::ProtocolSerialize => "PROTOCOL_SERIALIZE",
            Self::RegisterToolFailed => "REGISTER_TOOL_FAILED",
            Self::RestoreBusy => "RESTORE_BUSY",
            Self::RestoreFailed => "RESTORE_FAILED",
            Self::ReloadMcpRuntimeFailed => "RELOAD_MCP_RUNTIME_FAILED",
            Self::ReloadMcpRuntimeInvalid => "RELOAD_MCP_RUNTIME_INVALID",
            Self::ResumeSessionInvalid => "RESUME_SESSION_INVALID",
            Self::ScheduleJobInvalid => "SCHEDULE_JOB_INVALID",
            Self::SchedulerLoadFailed => "SCHEDULER_LOAD_FAILED",
            Self::SchedulerTargetFailed => "SCHEDULER_TARGET_FAILED",
            Self::SearchMcpCatalogFailed => "SEARCH_MCP_CATALOG_FAILED",
            Self::SearchMcpCatalogInvalid => "SEARCH_MCP_CATALOG_INVALID",
            Self::SendInputInvalid => "SEND_INPUT_INVALID",
            Self::SetJobEnabledInvalid => "SET_JOB_ENABLED_INVALID",
            Self::SetPriorityInvalid => "SET_PRIORITY_INVALID",
            Self::SetQuotaInvalid => "SET_QUOTA_INVALID",
            Self::SetGenInvalid => "SET_GEN_INVALID",
            Self::SpawnFailed => "SPAWN_FAILED",
            Self::StatusInvalid => "STATUS_INVALID",
            Self::StopOutputInvalid => "STOP_OUTPUT_INVALID",
            Self::StopOrchestrationInvalid => "STOP_ORCHESTRATION_INVALID",
            Self::TestManagedMcpServerFailed => "TEST_MANAGED_MCP_SERVER_FAILED",
            Self::TestManagedMcpServerInvalid => "TEST_MANAGED_MCP_SERVER_INVALID",
            Self::ToolNotFound => "TOOL_NOT_FOUND",
            Self::ToolRegistryMutationForbidden => "TOOL_REGISTRY_MUTATION_FORBIDDEN",
            Self::UnregisterToolFailed => "UNREGISTER_TOOL_FAILED",
        }
    }
}

impl std::fmt::Display for ControlErrorCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ProtocolParseError {
    #[error("Empty header")]
    EmptyHeader,

    #[error("Invalid header format. Expected: <OPCODE> <AGENT_ID> <CONTENT_LENGTH>")]
    InvalidHeaderFormat,

    #[error("Unknown opcode: {0}")]
    UnknownOpcode(String),

    #[error("Invalid content length")]
    InvalidContentLength,

    #[error("Content length {requested} exceeds protocol limit {max}")]
    ContentLengthTooLarge { requested: usize, max: usize },
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ProtocolEnvelope<T> {
    pub protocol_version: String,
    pub schema_id: String,
    pub request_id: String,
    pub ok: bool,
    pub code: String,
    pub data: Option<T>,
    pub error: Option<ProtocolEnvelopeError>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ProtocolEnvelopeError {
    pub message: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct HelloRequest {
    #[serde(default)]
    pub supported_versions: Vec<String>,
    #[serde(default)]
    pub required_capabilities: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct HelloResponse {
    pub negotiated_version: String,
    pub enabled_capabilities: Vec<String>,
    pub legacy_fallback_allowed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OpCode {
    Hello,
    Ping,
    Load,
    Exec,
    SendInput,
    ContinueOutput,
    StopOrchestration,
    CreateManagedMcpServer,
    DeleteOrchestration,
    StopOutput,
    Kill,
    Term,
    Status,
    Shutdown,
    Subscribe,
    MemoryWrite,
    ListModels,
    SelectModel,
    ModelInfo,
    BackendDiag,
    SetGen,
    GetGen,
    SetPriority,
    GetQuota,
    SetQuota,
    Checkpoint,
    CoreDump,
    CoreDumpInfo,
    ReplayCoreDump,
    Restore,
    ResumeSession,
    ScheduleJob,
    SetJobEnabled,
    DeleteJob,
    Orchestrate,
    ListOrchestrations,
    OrchestrationStatus,
    PatchManagedMcpServer,
    ListJobs,
    ListArtifacts,
    ListCoreDumps,
    RemoveManagedMcpServer,
    RetryTask,
    ListTools,
    ListMcpCatalogProviders,
    ReloadMcpRuntime,
    ImportMcpCatalogServer,
    RegisterTool,
    ToolInfo,
    TestManagedMcpServer,
    UnregisterTool,
    SearchMcpCatalog,
    Auth,
}

impl OpCode {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_uppercase().as_str() {
            "HELLO" => Some(Self::Hello),
            "PING" => Some(Self::Ping),
            "LOAD" => Some(Self::Load),
            "EXEC" => Some(Self::Exec),
            "SEND_INPUT" => Some(Self::SendInput),
            "CONTINUE_OUTPUT" => Some(Self::ContinueOutput),
            "STOP_ORCHESTRATION" => Some(Self::StopOrchestration),
            "CREATE_MANAGED_MCP_SERVER" => Some(Self::CreateManagedMcpServer),
            "DELETE_ORCHESTRATION" => Some(Self::DeleteOrchestration),
            "STOP_OUTPUT" => Some(Self::StopOutput),
            "KILL" => Some(Self::Kill),
            "TERM" => Some(Self::Term),
            "STATUS" => Some(Self::Status),
            "SHUTDOWN" => Some(Self::Shutdown),
            "SUBSCRIBE" => Some(Self::Subscribe),
            "MEMW" => Some(Self::MemoryWrite),
            "LIST_MODELS" => Some(Self::ListModels),
            "SELECT_MODEL" => Some(Self::SelectModel),
            "MODEL_INFO" => Some(Self::ModelInfo),
            "BACKEND_DIAG" => Some(Self::BackendDiag),
            "SET_GEN" => Some(Self::SetGen),
            "GET_GEN" => Some(Self::GetGen),
            "SET_PRIORITY" => Some(Self::SetPriority),
            "GET_QUOTA" => Some(Self::GetQuota),
            "SET_QUOTA" => Some(Self::SetQuota),
            "CHECKPOINT" => Some(Self::Checkpoint),
            "COREDUMP" => Some(Self::CoreDump),
            "COREDUMP_INFO" => Some(Self::CoreDumpInfo),
            "REPLAY_COREDUMP" => Some(Self::ReplayCoreDump),
            "RESTORE" => Some(Self::Restore),
            "RESUME_SESSION" => Some(Self::ResumeSession),
            "SCHEDULE_JOB" => Some(Self::ScheduleJob),
            "SET_JOB_ENABLED" => Some(Self::SetJobEnabled),
            "DELETE_JOB" => Some(Self::DeleteJob),
            "ORCHESTRATE" => Some(Self::Orchestrate),
            "LIST_ORCHESTRATIONS" => Some(Self::ListOrchestrations),
            "ORCHESTRATION_STATUS" => Some(Self::OrchestrationStatus),
            "PATCH_MANAGED_MCP_SERVER" => Some(Self::PatchManagedMcpServer),
            "LIST_JOBS" => Some(Self::ListJobs),
            "LIST_ARTIFACTS" => Some(Self::ListArtifacts),
            "LIST_COREDUMPS" => Some(Self::ListCoreDumps),
            "REMOVE_MANAGED_MCP_SERVER" => Some(Self::RemoveManagedMcpServer),
            "RETRY_TASK" => Some(Self::RetryTask),
            "LIST_TOOLS" => Some(Self::ListTools),
            "LIST_MCP_CATALOG_PROVIDERS" => Some(Self::ListMcpCatalogProviders),
            "RELOAD_MCP_RUNTIME" => Some(Self::ReloadMcpRuntime),
            "IMPORT_MCP_CATALOG_SERVER" => Some(Self::ImportMcpCatalogServer),
            "REGISTER_TOOL" => Some(Self::RegisterTool),
            "TOOL_INFO" => Some(Self::ToolInfo),
            "TEST_MANAGED_MCP_SERVER" => Some(Self::TestManagedMcpServer),
            "UNREGISTER_TOOL" => Some(Self::UnregisterTool),
            "SEARCH_MCP_CATALOG" => Some(Self::SearchMcpCatalog),
            "AUTH" => Some(Self::Auth),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Hello => "HELLO",
            Self::Ping => "PING",
            Self::Load => "LOAD",
            Self::Exec => "EXEC",
            Self::SendInput => "SEND_INPUT",
            Self::ContinueOutput => "CONTINUE_OUTPUT",
            Self::StopOrchestration => "STOP_ORCHESTRATION",
            Self::CreateManagedMcpServer => "CREATE_MANAGED_MCP_SERVER",
            Self::DeleteOrchestration => "DELETE_ORCHESTRATION",
            Self::StopOutput => "STOP_OUTPUT",
            Self::Kill => "KILL",
            Self::Term => "TERM",
            Self::Status => "STATUS",
            Self::Shutdown => "SHUTDOWN",
            Self::Subscribe => "SUBSCRIBE",
            Self::MemoryWrite => "MEMW",
            Self::ListModels => "LIST_MODELS",
            Self::SelectModel => "SELECT_MODEL",
            Self::ModelInfo => "MODEL_INFO",
            Self::BackendDiag => "BACKEND_DIAG",
            Self::SetGen => "SET_GEN",
            Self::GetGen => "GET_GEN",
            Self::SetPriority => "SET_PRIORITY",
            Self::GetQuota => "GET_QUOTA",
            Self::SetQuota => "SET_QUOTA",
            Self::Checkpoint => "CHECKPOINT",
            Self::CoreDump => "COREDUMP",
            Self::CoreDumpInfo => "COREDUMP_INFO",
            Self::ReplayCoreDump => "REPLAY_COREDUMP",
            Self::Restore => "RESTORE",
            Self::ResumeSession => "RESUME_SESSION",
            Self::ScheduleJob => "SCHEDULE_JOB",
            Self::SetJobEnabled => "SET_JOB_ENABLED",
            Self::DeleteJob => "DELETE_JOB",
            Self::Orchestrate => "ORCHESTRATE",
            Self::ListOrchestrations => "LIST_ORCHESTRATIONS",
            Self::OrchestrationStatus => "ORCHESTRATION_STATUS",
            Self::PatchManagedMcpServer => "PATCH_MANAGED_MCP_SERVER",
            Self::ListJobs => "LIST_JOBS",
            Self::ListArtifacts => "LIST_ARTIFACTS",
            Self::ListCoreDumps => "LIST_COREDUMPS",
            Self::RemoveManagedMcpServer => "REMOVE_MANAGED_MCP_SERVER",
            Self::RetryTask => "RETRY_TASK",
            Self::ListTools => "LIST_TOOLS",
            Self::ListMcpCatalogProviders => "LIST_MCP_CATALOG_PROVIDERS",
            Self::ReloadMcpRuntime => "RELOAD_MCP_RUNTIME",
            Self::ImportMcpCatalogServer => "IMPORT_MCP_CATALOG_SERVER",
            Self::RegisterTool => "REGISTER_TOOL",
            Self::ToolInfo => "TOOL_INFO",
            Self::TestManagedMcpServer => "TEST_MANAGED_MCP_SERVER",
            Self::UnregisterTool => "UNREGISTER_TOOL",
            Self::SearchMcpCatalog => "SEARCH_MCP_CATALOG",
            Self::Auth => "AUTH",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandHeader {
    pub opcode: OpCode,
    pub agent_id: String,
    pub content_length: usize,
}

impl CommandHeader {
    pub fn parse(line: &str) -> Result<Self, ProtocolParseError> {
        let parts: Vec<&str> = line.split_whitespace().collect();

        if parts.is_empty() {
            return Err(ProtocolParseError::EmptyHeader);
        }

        if parts.len() != 3 {
            return Err(ProtocolParseError::InvalidHeaderFormat);
        }

        let opcode = OpCode::parse(parts[0])
            .ok_or_else(|| ProtocolParseError::UnknownOpcode(parts[0].to_string()))?;
        let agent_id = parts[1].to_string();
        let content_length = parts[2]
            .parse::<usize>()
            .map_err(|_| ProtocolParseError::InvalidContentLength)?;

        validate_content_length(content_length)?;

        Ok(Self {
            opcode,
            agent_id,
            content_length,
        })
    }

    pub fn encode(&self) -> String {
        format!(
            "{} {} {}",
            self.opcode.as_str(),
            self.agent_id,
            self.content_length
        )
    }
}

pub fn validate_content_length(content_length: usize) -> Result<(), ProtocolParseError> {
    if content_length > MAX_CONTENT_LENGTH {
        Err(ProtocolParseError::ContentLengthTooLarge {
            requested: content_length,
            max: MAX_CONTENT_LENGTH,
        })
    } else {
        Ok(())
    }
}

pub fn encode_command(
    opcode: OpCode,
    agent_id: &str,
    payload: &[u8],
) -> Result<Vec<u8>, ProtocolParseError> {
    validate_content_length(payload.len())?;
    let mut out = format!("{} {} {}\n", opcode.as_str(), agent_id, payload.len()).into_bytes();
    out.extend_from_slice(payload);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::{
        encode_command, CommandHeader, ControlErrorCode, OpCode, ProtocolParseError,
        MAX_CONTENT_LENGTH,
    };

    #[test]
    fn parses_command_header() {
        let header = CommandHeader::parse("EXEC agent_1 42").expect("parse header");
        assert_eq!(header.opcode, OpCode::Exec);
        assert_eq!(header.agent_id, "agent_1");
        assert_eq!(header.content_length, 42);
    }

    #[test]
    fn control_error_code_formats_stable_wire_codes() {
        assert_eq!(ControlErrorCode::LoadBusy.as_str(), "LOAD_BUSY");
        assert_eq!(
            ControlErrorCode::StatusInvalid.to_string(),
            "STATUS_INVALID"
        );
        assert_eq!(ControlErrorCode::NoModel.as_str(), "NO_MODEL");
        assert_eq!(
            ControlErrorCode::ContinueOutputInvalid.as_str(),
            "CONTINUE_OUTPUT_INVALID"
        );
    }

    #[test]
    fn rejects_unknown_opcode() {
        let err = CommandHeader::parse("NOPE agent_1 0").expect_err("unknown opcode must fail");
        assert_eq!(err, ProtocolParseError::UnknownOpcode("NOPE".to_string()));
    }

    #[test]
    fn parses_core_dump_opcodes() {
        assert_eq!(OpCode::parse("COREDUMP"), Some(OpCode::CoreDump));
        assert_eq!(OpCode::parse("COREDUMP_INFO"), Some(OpCode::CoreDumpInfo));
        assert_eq!(OpCode::parse("LIST_COREDUMPS"), Some(OpCode::ListCoreDumps));
        assert_eq!(
            OpCode::parse("REPLAY_COREDUMP"),
            Some(OpCode::ReplayCoreDump)
        );
    }

    #[test]
    fn rejects_oversized_payload() {
        let err = encode_command(OpCode::Exec, "agent_1", &vec![0_u8; MAX_CONTENT_LENGTH + 1])
            .expect_err("oversized payload must fail");
        assert!(matches!(
            err,
            ProtocolParseError::ContentLengthTooLarge { .. }
        ));
    }
}
