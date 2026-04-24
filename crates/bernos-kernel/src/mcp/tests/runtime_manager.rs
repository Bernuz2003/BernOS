use std::fs;

use crate::config::KernelConfig;
use crate::mcp::registry::ManagedMcpRegistry;
use crate::mcp::runtime_manager::McpRuntimeManager;
use crate::mcp::test_support::{
    discovery_only_stdio_server_script, open_storage, stdio_server_config, unique_temp_dir,
    write_server_script,
};
use crate::tool_registry::ToolRegistry;

#[test]
fn shutdown_unregisters_runtime_tools() {
    let temp_dir = unique_temp_dir("bernos-mcp-runtime-manager-shutdown");
    fs::create_dir_all(&temp_dir).expect("create temp dir");
    let script_path = write_server_script(
        &temp_dir,
        "alpha-mcp.sh",
        &discovery_only_stdio_server_script("alpha"),
    );

    let server = stdio_server_config("alpha", &script_path, &temp_dir);
    let mut storage = open_storage(&temp_dir.join("shutdown.db"));
    let managed_registry =
        ManagedMcpRegistry::load(&mut storage, &[server]).expect("load managed registry");
    let mut tool_registry = ToolRegistry::with_builtins();
    let mut manager = McpRuntimeManager::start(
        &kernel_config_with_mcp_enabled(),
        &managed_registry,
        &mut tool_registry,
    )
    .expect("start runtime manager");

    assert!(tool_registry.get("alpha.echo").is_some());

    manager
        .shutdown(&mut tool_registry)
        .expect("shutdown runtime manager");

    assert!(tool_registry.get("alpha.echo").is_none());

    let _ = fs::remove_dir_all(temp_dir);
}

#[test]
fn reload_replaces_runtime_tools_and_reports_server_delta() {
    let alpha_dir = unique_temp_dir("bernos-mcp-runtime-manager-alpha");
    fs::create_dir_all(&alpha_dir).expect("create alpha dir");
    let alpha_script = write_server_script(
        &alpha_dir,
        "alpha-mcp.sh",
        &discovery_only_stdio_server_script("alpha"),
    );
    let alpha_server = stdio_server_config("alpha", &alpha_script, &alpha_dir);
    let mut alpha_storage = open_storage(&alpha_dir.join("alpha.db"));
    let alpha_registry =
        ManagedMcpRegistry::load(&mut alpha_storage, &[alpha_server]).expect("load alpha registry");

    let beta_dir = unique_temp_dir("bernos-mcp-runtime-manager-beta");
    fs::create_dir_all(&beta_dir).expect("create beta dir");
    let beta_script = write_server_script(
        &beta_dir,
        "beta-mcp.sh",
        &discovery_only_stdio_server_script("beta"),
    );
    let beta_server = stdio_server_config("beta", &beta_script, &beta_dir);
    let mut beta_storage = open_storage(&beta_dir.join("beta.db"));
    let beta_registry =
        ManagedMcpRegistry::load(&mut beta_storage, &[beta_server]).expect("load beta registry");

    let config = kernel_config_with_mcp_enabled();
    let mut tool_registry = ToolRegistry::with_builtins();
    let mut manager = McpRuntimeManager::start(&config, &alpha_registry, &mut tool_registry)
        .expect("start runtime manager");

    assert!(tool_registry.get("alpha.echo").is_some());
    assert_eq!(manager.active_server_ids(), vec!["alpha".to_string()]);

    let report = manager
        .reload(&beta_registry, &mut tool_registry)
        .expect("reload runtime manager");

    assert_eq!(report.previous_server_ids, vec!["alpha".to_string()]);
    assert_eq!(report.active_server_ids, vec!["beta".to_string()]);
    assert_eq!(report.removed_server_ids, vec!["alpha".to_string()]);
    assert_eq!(report.added_server_ids, vec!["beta".to_string()]);
    assert_eq!(report.previous_tool_count, 1);
    assert_eq!(report.active_tool_count, 1);
    assert!(tool_registry.get("alpha.echo").is_none());
    assert!(tool_registry.get("beta.echo").is_some());
    assert_eq!(manager.active_server_ids(), vec!["beta".to_string()]);
    assert_eq!(
        manager
            .status_snapshot()
            .map(|snapshot| {
                snapshot
                    .servers
                    .into_iter()
                    .map(|server| server.server_id)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default(),
        vec!["beta".to_string()]
    );

    manager
        .shutdown(&mut tool_registry)
        .expect("shutdown runtime manager");

    let _ = fs::remove_dir_all(alpha_dir);
    let _ = fs::remove_dir_all(beta_dir);
}

fn kernel_config_with_mcp_enabled() -> KernelConfig {
    let mut config = KernelConfig::default();
    config.mcp.enabled = true;
    config
}
