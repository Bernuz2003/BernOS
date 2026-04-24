/// Process state tracking and policies.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq)]
pub enum ProcessState {
    Ready,
    Running,
    AwaitingTurnDecision,
    WaitingForInput,
    WaitingForHumanInput,
    Parked,
    WaitingForSyscall,
    Finished,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ResidentSlotState {
    #[default]
    Unbound,
    Allocated,
    ParkRequested,
    SnapshotSaved,
    Restoring,
}

impl ResidentSlotState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Unbound => "unbound",
            Self::Allocated => "allocated",
            Self::ParkRequested => "park_requested",
            Self::SnapshotSaved => "snapshot_saved",
            Self::Restoring => "restoring",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ResidentSlotPolicy {
    #[default]
    Unmanaged,
    ParkAndResume,
}

impl ResidentSlotPolicy {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Unmanaged => "unmanaged",
            Self::ParkAndResume => "park_and_resume",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProcessLifecyclePolicy {
    Ephemeral,
    Interactive,
}

impl ProcessLifecyclePolicy {
    pub fn is_interactive(self) -> bool {
        matches!(self, Self::Interactive)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum HumanInputRequestKind {
    #[default]
    Question,
    Approval,
}

impl HumanInputRequestKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Question => "question",
            Self::Approval => "approval",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct HumanInputRequest {
    pub request_id: String,
    pub kind: HumanInputRequestKind,
    pub question: String,
    pub details: Option<String>,
    pub choices: Vec<String>,
    pub allow_free_text: bool,
    pub placeholder: Option<String>,
    pub requested_at_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct PendingCapabilityBindingCandidate {
    pub category: String,
    pub server_id: String,
    pub server_display_name: Option<String>,
    pub preview_label: Option<String>,
    pub tool_names: Vec<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum PendingCapabilityRequestResolutionState {
    #[default]
    Pending,
    Approved,
    Rejected,
}

impl PendingCapabilityRequestResolutionState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Approved => "approved",
            Self::Rejected => "rejected",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct PendingCapabilityRequest {
    pub request_id: String,
    pub session_id: String,
    pub pid: u64,
    pub requested_categories: Vec<String>,
    pub reason: String,
    pub candidate_bindings: Vec<PendingCapabilityBindingCandidate>,
    pub requested_at_ms: i64,
    pub resolution_state: PendingCapabilityRequestResolutionState,
}
