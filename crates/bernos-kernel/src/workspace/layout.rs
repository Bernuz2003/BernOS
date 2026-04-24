use std::fs;
use std::path::PathBuf;

use crate::config::{ensure_workspace_root, kernel_config};

const AGENT_WORKSPACE_DIR: &str = "files";
const REMOTE_CONTENT_DIR: &str = "remote-content";
const RUNTIME_TEMP_DIR: &str = ".runtime-tmp";

pub(crate) fn runtime_storage_root() -> Result<PathBuf, String> {
    ensure_workspace_root()
}

pub(crate) fn agent_workspace_root() -> Result<PathBuf, String> {
    ensure_directory(
        runtime_storage_root()?.join(AGENT_WORKSPACE_DIR),
        "agent workspace root",
    )
}

pub(crate) fn remote_content_root() -> Result<PathBuf, String> {
    ensure_directory(
        agent_workspace_root()?.join(REMOTE_CONTENT_DIR),
        "remote content root",
    )
}

pub(crate) fn remote_content_session_root(
    session_id: Option<&str>,
    pid: Option<u64>,
) -> Result<PathBuf, String> {
    let bucket = session_id
        .map(ToString::to_string)
        .or_else(|| pid.map(|value| format!("pid-{value}")))
        .unwrap_or_else(|| "shared".to_string());
    ensure_directory(
        remote_content_root()?.join(bucket),
        "remote content session root",
    )
}

pub(crate) fn runtime_temp_root() -> Result<PathBuf, String> {
    ensure_directory(
        runtime_storage_root()?.join(RUNTIME_TEMP_DIR),
        "runtime temp root",
    )
}

pub(crate) fn tool_audit_log_path() -> Result<PathBuf, String> {
    let configured = PathBuf::from(&kernel_config().tools.audit_log_file);
    let path = if configured.is_absolute() {
        configured
    } else {
        runtime_storage_root()?.join(configured)
    };
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|err| {
            format!(
                "Failed to create tool audit directory '{}': {}",
                parent.display(),
                err
            )
        })?;
    }
    Ok(path)
}

fn ensure_directory(path: PathBuf, label: &str) -> Result<PathBuf, String> {
    fs::create_dir_all(&path)
        .map_err(|err| format!("Failed to create {label} '{}': {}", path.display(), err))?;
    fs::canonicalize(&path)
        .map_err(|err| format!("Failed to resolve {label} '{}': {}", path.display(), err))
}

#[cfg(test)]
#[path = "tests/layout.rs"]
mod tests;
