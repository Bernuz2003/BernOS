use std::fs;
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone)]
pub(super) struct PreparedSwapTarget {
    pub final_path: PathBuf,
}

pub(super) fn resolve_valid_swap_dir(requested: Option<PathBuf>) -> Result<PathBuf, String> {
    let workspace_root = crate::config::ensure_workspace_root()?;
    let base_dir = workspace_root
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| workspace_root.clone());

    let candidate = requested.unwrap_or_else(|| workspace_root.join("swap"));

    if !candidate.is_absolute() {
        for comp in candidate.components() {
            if matches!(
                comp,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            ) {
                return Err(format!(
                    "Invalid swap path {:?}: traversal or absolute components are not allowed for relative paths",
                    candidate
                ));
            }
        }
    }

    let candidate_abs = if candidate.is_absolute() {
        candidate
    } else {
        base_dir.join(candidate)
    };

    fs::create_dir_all(&candidate_abs)
        .map_err(|e| format!("Failed to create swap dir {:?}: {}", candidate_abs, e))?;

    let workspace_canon = workspace_root;
    let candidate_canon = fs::canonicalize(&candidate_abs)
        .map_err(|e| format!("Failed to canonicalize swap dir {:?}: {}", candidate_abs, e))?;

    if !candidate_canon.starts_with(&workspace_canon) {
        return Err(format!(
            "Swap directory must be inside workspace root (workspace={:?}, requested={:?})",
            workspace_canon, candidate_canon
        ));
    }

    Ok(candidate_canon)
}

pub(super) fn prepare_swap_target(
    base_dir: &Path,
    file_name: &str,
) -> Result<PreparedSwapTarget, String> {
    let candidate = Path::new(file_name);
    let mut components = candidate.components();
    let single_normal_component = matches!(components.next(), Some(Component::Normal(_)))
        && components.next().is_none()
        && candidate.file_name().is_some();
    if !single_normal_component {
        return Err(format!(
            "Swap path safety violation: snapshot filename '{}' must not contain path separators",
            file_name
        ));
    }

    let final_path = base_dir.join(file_name);

    if final_path.parent() != Some(base_dir) {
        return Err("Swap path safety violation: computed file path escaped base dir".to_string());
    }

    Ok(PreparedSwapTarget { final_path })
}

#[cfg(test)]
mod tests {
    use super::prepare_swap_target;
    use std::path::Path;

    #[test]
    fn prepare_swap_target_accepts_plain_snapshot_filenames() {
        let target = prepare_swap_target(
            Path::new("workspace/swap"),
            "pid_1_slot_7_123__llamacpp-slot-v1__k-f16__v-f16.swap",
        )
        .expect("plain filename should stay inside base dir");
        assert_eq!(
            target.final_path,
            Path::new("workspace/swap")
                .join("pid_1_slot_7_123__llamacpp-slot-v1__k-f16__v-f16.swap")
        );
    }

    #[test]
    fn prepare_swap_target_rejects_nested_paths() {
        let err = prepare_swap_target(Path::new("workspace/swap"), "nested/pid_1_slot_7.swap")
            .expect_err("nested paths must be rejected");
        assert!(err.contains("must not contain path separators"));
    }
}
