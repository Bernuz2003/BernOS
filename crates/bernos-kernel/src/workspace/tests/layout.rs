use super::{agent_workspace_root, remote_content_root, runtime_storage_root, runtime_temp_root};

#[test]
fn workspace_layout_separates_agent_and_runtime_roots() {
    let runtime_root = runtime_storage_root().expect("runtime storage root");
    let agent_root = agent_workspace_root().expect("agent workspace root");
    let remote_root = remote_content_root().expect("remote content root");
    let temp_root = runtime_temp_root().expect("runtime temp root");

    assert!(agent_root.starts_with(&runtime_root));
    assert!(remote_root.starts_with(&agent_root));
    assert!(temp_root.starts_with(&runtime_root));
    assert_ne!(agent_root, runtime_root);
    assert_ne!(temp_root, agent_root);
}
