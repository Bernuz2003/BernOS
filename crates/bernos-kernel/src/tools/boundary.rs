use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BoundaryMode {
    AllowAll,
    DenyAll,
}

impl BoundaryMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AllowAll => "allow_all",
            Self::DenyAll => "deny_all",
        }
    }
}

impl Default for BoundaryMode {
    fn default() -> Self {
        Self::AllowAll
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FilesystemBoundaryPolicy {
    #[serde(default)]
    pub mode: BoundaryMode,
    #[serde(default = "default_write_enabled_by_default")]
    pub write_enabled_by_default: bool,
    #[serde(default)]
    pub denied_paths: Vec<String>,
    #[serde(default)]
    pub denied_subtrees: Vec<String>,
    #[serde(default)]
    pub write_denied_paths: Vec<String>,
    #[serde(default)]
    pub sensitive_path_overrides: Vec<String>,
}

impl Default for FilesystemBoundaryPolicy {
    fn default() -> Self {
        Self {
            mode: BoundaryMode::AllowAll,
            write_enabled_by_default: default_write_enabled_by_default(),
            denied_paths: Vec::new(),
            denied_subtrees: Vec::new(),
            write_denied_paths: Vec::new(),
            sensitive_path_overrides: Vec::new(),
        }
    }
}

impl FilesystemBoundaryPolicy {
    pub fn allows_by_default(&self) -> bool {
        matches!(self.mode, BoundaryMode::AllowAll)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WebBoundaryPolicy {
    #[serde(default)]
    pub mode: BoundaryMode,
    #[serde(default)]
    pub denied_hosts: Vec<String>,
    #[serde(default)]
    pub denied_url_patterns: Vec<String>,
    #[serde(default)]
    pub restricted_schemes: Vec<String>,
}

impl Default for WebBoundaryPolicy {
    fn default() -> Self {
        Self {
            mode: BoundaryMode::AllowAll,
            denied_hosts: Vec::new(),
            denied_url_patterns: Vec::new(),
            restricted_schemes: Vec::new(),
        }
    }
}

impl WebBoundaryPolicy {
    pub fn allows_by_default(&self) -> bool {
        matches!(self.mode, BoundaryMode::AllowAll)
    }
}

fn default_write_enabled_by_default() -> bool {
    true
}
