use std::path::Path;

use super::{resolve_script_arg, truncate_output};
use crate::config::kernel_config;

#[test]
fn truncate_output_preserves_utf8_boundaries() {
    let limit = kernel_config().tools.output_truncate_len;
    let text = format!("{}😀", "a".repeat(limit));
    let truncated = truncate_output(&text);
    assert!(truncated.starts_with(&"a".repeat(limit)));
    assert!(truncated.ends_with("... (Output Truncated)"));
    assert!(!truncated.contains('😀'));
}

#[test]
fn resolve_script_arg_preserves_workspace_relative_temp_paths() {
    let cwd = Path::new("/workspace");
    let script = Path::new("/workspace/.runtime-tmp/agent_script_1_2.py");

    let resolved = resolve_script_arg(cwd, script).expect("relative script path");

    assert_eq!(resolved, ".runtime-tmp/agent_script_1_2.py");
}
