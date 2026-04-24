use serde::{Deserialize, Serialize};

use crate::config::{McpServerConfig, McpTransportConfig, McpTrustLevel};
use crate::mcp::catalog::models::{
    McpCatalogInstallTemplate, McpCatalogRequirementField, McpCatalogServerPackage,
};
use crate::mcp::registry::capabilities::resolved_capability_bindings;
use crate::tools::invocation::normalize_tool_name;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ManagedMcpSourceKind {
    Manual,
    RegistryImport,
    ConfigSeed,
}

impl ManagedMcpSourceKind {
    pub(crate) const fn as_str(&self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::RegistryImport => "registry_import",
            Self::ConfigSeed => "config_seed",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ManagedMcpGlobalState {
    InstalledDisabled,
    GloballyEnabled,
}

impl ManagedMcpGlobalState {
    pub(crate) const fn as_str(&self) -> &'static str {
        match self {
            Self::InstalledDisabled => "installed_disabled",
            Self::GloballyEnabled => "globally_enabled",
        }
    }
}

impl std::str::FromStr for ManagedMcpGlobalState {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim() {
            "installed_disabled" => Ok(Self::InstalledDisabled),
            "globally_enabled" => Ok(Self::GloballyEnabled),
            other => Err(format!("unsupported managed MCP global state '{other}'")),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ManagedMcpApprovalPolicy {
    Direct,
    ApprovalRequired,
}

impl ManagedMcpApprovalPolicy {
    pub(crate) const fn as_str(&self) -> &'static str {
        match self {
            Self::Direct => "direct",
            Self::ApprovalRequired => "approval_required",
        }
    }
}

impl std::str::FromStr for ManagedMcpApprovalPolicy {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim() {
            "direct" => Ok(Self::Direct),
            "approval_required" => Ok(Self::ApprovalRequired),
            other => Err(format!("unsupported managed MCP approval policy '{other}'")),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ManagedMcpRootsPolicy {
    Disabled,
    Enabled,
}

impl ManagedMcpRootsPolicy {
    pub(crate) const fn as_str(&self) -> &'static str {
        match self {
            Self::Disabled => "disabled",
            Self::Enabled => "enabled",
        }
    }
}

impl std::str::FromStr for ManagedMcpRootsPolicy {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim() {
            "disabled" => Ok(Self::Disabled),
            "enabled" => Ok(Self::Enabled),
            other => Err(format!("unsupported managed MCP roots policy '{other}'")),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ManagedMcpDiscoveryStatus {
    Unknown,
    Cached,
    Failed,
}

impl ManagedMcpDiscoveryStatus {
    pub(crate) const fn as_str(&self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::Cached => "cached",
            Self::Failed => "failed",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct CapabilityBinding {
    pub(crate) category: String,
    #[serde(default)]
    pub(crate) preview_label: Option<String>,
    #[serde(default)]
    pub(crate) tool_subset: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct ManagedMcpDiscoveredToolPreview {
    pub(crate) bernos_tool_name: String,
    pub(crate) target_name: String,
    #[serde(default)]
    pub(crate) title: Option<String>,
    pub(crate) description: String,
    pub(crate) dangerous: bool,
    pub(crate) default_allowlisted: bool,
    pub(crate) approval_required: bool,
    pub(crate) read_only_hint: bool,
    pub(crate) destructive_hint: bool,
    pub(crate) idempotent_hint: bool,
    pub(crate) open_world_hint: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct ManagedMcpPromptPreview {
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) title: Option<String>,
    #[serde(default)]
    pub(crate) description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct ManagedMcpResourcePreview {
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) title: Option<String>,
    pub(crate) uri: String,
    #[serde(default)]
    pub(crate) description: Option<String>,
    #[serde(default)]
    pub(crate) mime_type: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct ManagedMcpTestResult {
    pub(crate) status: String,
    pub(crate) tested_at_ms: i64,
    #[serde(default)]
    pub(crate) detail: Option<String>,
    #[serde(default)]
    pub(crate) tool_count: usize,
    #[serde(default)]
    pub(crate) prompt_count: usize,
    #[serde(default)]
    pub(crate) resource_count: usize,
    #[serde(default)]
    pub(crate) latency_ms: Option<u64>,
    #[serde(default)]
    pub(crate) discovered_tools: Vec<ManagedMcpDiscoveredToolPreview>,
    #[serde(default)]
    pub(crate) prompts: Vec<ManagedMcpPromptPreview>,
    #[serde(default)]
    pub(crate) resources: Vec<ManagedMcpResourcePreview>,
}

impl ManagedMcpTestResult {
    pub(crate) fn success(
        tested_at_ms: i64,
        tool_count: usize,
        prompt_count: usize,
        resource_count: usize,
        latency_ms: Option<u64>,
    ) -> Self {
        Self {
            status: "reachable".to_string(),
            tested_at_ms,
            detail: None,
            tool_count,
            prompt_count,
            resource_count,
            latency_ms,
            discovered_tools: Vec::new(),
            prompts: Vec::new(),
            resources: Vec::new(),
        }
    }

    pub(crate) fn failure(tested_at_ms: i64, detail: String) -> Self {
        Self {
            status: "unreachable".to_string(),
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

    pub(crate) fn with_preview(
        mut self,
        discovered_tools: Vec<ManagedMcpDiscoveredToolPreview>,
        prompts: Vec<ManagedMcpPromptPreview>,
        resources: Vec<ManagedMcpResourcePreview>,
    ) -> Self {
        self.tool_count = discovered_tools.len();
        self.prompt_count = prompts.len();
        self.resource_count = resources.len();
        self.discovered_tools = discovered_tools;
        self.prompts = prompts;
        self.resources = resources;
        self
    }

    pub(crate) fn reachable(&self) -> bool {
        self.status == "reachable"
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct ManagedMcpServerRecord {
    pub(crate) server_id: String,
    pub(crate) source_kind: ManagedMcpSourceKind,
    #[serde(default)]
    pub(crate) provider_id: Option<String>,
    #[serde(default)]
    pub(crate) package_ref: Option<String>,
    pub(crate) display_name: String,
    #[serde(default)]
    pub(crate) description: Option<String>,
    pub(crate) transport: McpTransportConfig,
    #[serde(default)]
    pub(crate) install_spec: Option<McpCatalogInstallTemplate>,
    #[serde(default)]
    pub(crate) env_requirements: Vec<McpCatalogRequirementField>,
    #[serde(default)]
    pub(crate) auth_requirements: Vec<McpCatalogRequirementField>,
    pub(crate) trust_policy: McpTrustLevel,
    pub(crate) approval_policy: ManagedMcpApprovalPolicy,
    pub(crate) roots_policy: ManagedMcpRootsPolicy,
    pub(crate) default_global_state: ManagedMcpGlobalState,
    #[serde(default)]
    pub(crate) discovery_cache: Option<McpCatalogServerPackage>,
    pub(crate) discovery_status: ManagedMcpDiscoveryStatus,
    #[serde(default)]
    pub(crate) last_test_result: Option<ManagedMcpTestResult>,
    #[serde(default)]
    pub(crate) capability_bindings: Vec<CapabilityBinding>,
    #[serde(default)]
    pub(crate) tool_prefix: Option<String>,
    #[serde(default)]
    pub(crate) exposed_tools: Vec<String>,
    #[serde(default)]
    pub(crate) default_allowlisted: bool,
    #[serde(default)]
    pub(crate) removed: bool,
    pub(crate) created_at_ms: i64,
    pub(crate) updated_at_ms: i64,
}

impl ManagedMcpServerRecord {
    pub(crate) fn is_globally_enabled(&self) -> bool {
        !self.removed
            && matches!(
                self.default_global_state,
                ManagedMcpGlobalState::GloballyEnabled
            )
    }

    pub(crate) fn from_config_seed(config: &McpServerConfig, now_ms: i64) -> Self {
        let tool_prefix = config
            .tool_prefix
            .as_deref()
            .and_then(|prefix| normalize_tool_name(prefix).ok());
        let mut exposed_tools = Vec::new();
        for tool in &config.exposed_tools {
            if let Ok(normalized) = normalize_tool_name(tool) {
                if !exposed_tools.contains(&normalized) {
                    exposed_tools.push(normalized);
                }
            }
        }

        Self {
            server_id: config.id.clone(),
            source_kind: ManagedMcpSourceKind::ConfigSeed,
            provider_id: None,
            package_ref: None,
            display_name: config.label.clone().unwrap_or_else(|| config.id.clone()),
            description: None,
            transport: config.transport.clone(),
            install_spec: None,
            env_requirements: Vec::new(),
            auth_requirements: Vec::new(),
            trust_policy: config.trust_level.clone(),
            approval_policy: if config.approval_required {
                ManagedMcpApprovalPolicy::ApprovalRequired
            } else {
                ManagedMcpApprovalPolicy::Direct
            },
            roots_policy: if config.roots_enabled {
                ManagedMcpRootsPolicy::Enabled
            } else {
                ManagedMcpRootsPolicy::Disabled
            },
            default_global_state: if config.enabled {
                ManagedMcpGlobalState::GloballyEnabled
            } else {
                ManagedMcpGlobalState::InstalledDisabled
            },
            discovery_cache: None,
            discovery_status: ManagedMcpDiscoveryStatus::Unknown,
            last_test_result: None,
            capability_bindings: resolved_capability_bindings(
                &config.capability_categories,
                config.label.as_deref(),
                config.id.as_str(),
                config.label.as_deref().unwrap_or(config.id.as_str()),
                tool_prefix.as_deref(),
                &config.transport,
                &exposed_tools,
            ),
            tool_prefix,
            exposed_tools,
            default_allowlisted: config.default_allowlisted,
            removed: false,
            created_at_ms: now_ms,
            updated_at_ms: now_ms,
        }
    }

    pub(crate) fn to_runtime_config(&self) -> Option<McpServerConfig> {
        if !self.is_globally_enabled() {
            return None;
        }

        match &self.transport {
            McpTransportConfig::Stdio { command, .. } if command.trim().is_empty() => None,
            _ => Some(McpServerConfig {
                id: self.server_id.clone(),
                label: Some(self.display_name.clone()),
                enabled: true,
                capability_categories: self
                    .capability_bindings
                    .iter()
                    .map(|binding| binding.category.clone())
                    .collect(),
                tool_prefix: self.tool_prefix.clone(),
                exposed_tools: self.exposed_tools.clone(),
                default_allowlisted: self.default_allowlisted,
                approval_required: matches!(
                    self.approval_policy,
                    ManagedMcpApprovalPolicy::ApprovalRequired
                ),
                roots_enabled: matches!(self.roots_policy, ManagedMcpRootsPolicy::Enabled),
                trust_level: self.trust_policy.clone(),
                transport: self.transport.clone(),
            }),
        }
    }

    pub(crate) fn to_probe_config(&self) -> Option<McpServerConfig> {
        if self.removed {
            return None;
        }

        match &self.transport {
            McpTransportConfig::Stdio { command, .. } if command.trim().is_empty() => None,
            _ => Some(McpServerConfig {
                id: self.server_id.clone(),
                label: Some(self.display_name.clone()),
                enabled: true,
                capability_categories: self
                    .capability_bindings
                    .iter()
                    .map(|binding| binding.category.clone())
                    .collect(),
                tool_prefix: self.tool_prefix.clone(),
                exposed_tools: self.exposed_tools.clone(),
                default_allowlisted: self.default_allowlisted,
                approval_required: matches!(
                    self.approval_policy,
                    ManagedMcpApprovalPolicy::ApprovalRequired
                ),
                roots_enabled: matches!(self.roots_policy, ManagedMcpRootsPolicy::Enabled),
                trust_level: self.trust_policy.clone(),
                transport: self.transport.clone(),
            }),
        }
    }

    pub(crate) fn backfill_missing_config_seed_capability_bindings(
        &mut self,
        config_seed: Option<&McpServerConfig>,
    ) -> bool {
        if self.source_kind != ManagedMcpSourceKind::ConfigSeed
            || self.removed
            || !self.capability_bindings.is_empty()
        {
            return false;
        }

        let explicit_categories = config_seed
            .map(|config| config.capability_categories.as_slice())
            .unwrap_or(&[]);
        let next_bindings = resolved_capability_bindings(
            explicit_categories,
            Some(self.display_name.as_str()),
            self.server_id.as_str(),
            self.display_name.as_str(),
            self.tool_prefix.as_deref(),
            &self.transport,
            &self.exposed_tools,
        );
        if next_bindings.is_empty() {
            return false;
        }

        self.capability_bindings = next_bindings;
        true
    }
}
