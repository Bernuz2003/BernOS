use std::collections::BTreeSet;

use thiserror::Error;

use crate::config::{KernelConfig, McpConfig, McpServerConfig};
use crate::mcp::bridge::McpBridgeRuntime;
use crate::mcp::status::McpBridgeStatusSnapshot;
use crate::tool_registry::ToolRegistry;

#[derive(Debug, Default)]
pub(crate) struct McpRuntimeManager {
    config: McpConfig,
    bridge: Option<McpBridgeRuntime>,
    active_servers: Vec<McpServerConfig>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct McpRuntimeReloadReport {
    pub(crate) global_runtime_enabled: bool,
    pub(crate) previous_server_ids: Vec<String>,
    pub(crate) active_server_ids: Vec<String>,
    pub(crate) removed_server_ids: Vec<String>,
    pub(crate) added_server_ids: Vec<String>,
    pub(crate) previous_tool_count: usize,
    pub(crate) active_tool_count: usize,
}

#[derive(Debug, Error)]
pub(crate) enum McpRuntimeManagerError {
    #[error("failed to start MCP bridge runtime: {0}")]
    BridgeStart(String),

    #[error("failed to unregister previous MCP runtime tool '{tool_name}': {detail}")]
    ToolUnregister { tool_name: String, detail: String },

    #[error("failed to reload MCP bridge runtime: {reload_error}")]
    ReloadFailed {
        reload_error: String,
        rollback_source: Option<String>,
    },
}

impl McpRuntimeManager {
    pub(crate) fn start(
        config: &KernelConfig,
        managed_registry: &crate::mcp::registry::ManagedMcpRegistry,
        tool_registry: &mut ToolRegistry,
    ) -> Result<Self, McpRuntimeManagerError> {
        let mcp_config = config.mcp.clone();
        let active_servers = effective_enabled_servers(&mcp_config, managed_registry);
        let bridge = McpBridgeRuntime::start_with_servers(
            &mcp_config,
            active_servers.clone(),
            tool_registry,
        )
        .map_err(McpRuntimeManagerError::BridgeStart)?;

        Ok(Self {
            config: mcp_config,
            bridge,
            active_servers,
        })
    }

    pub(crate) fn reload(
        &mut self,
        managed_registry: &crate::mcp::registry::ManagedMcpRegistry,
        tool_registry: &mut ToolRegistry,
    ) -> Result<McpRuntimeReloadReport, McpRuntimeManagerError> {
        let previous_servers = self.active_servers.clone();
        let previous_server_ids = server_ids(&previous_servers);
        let previous_tool_count = self.registered_tool_count();
        let previous_registered_tools = self.stop_bridge();
        unregister_runtime_tools(tool_registry, &previous_registered_tools)?;

        let next_servers = effective_enabled_servers(&self.config, managed_registry);
        match McpBridgeRuntime::start_with_servers(
            &self.config,
            next_servers.clone(),
            tool_registry,
        ) {
            Ok(next_bridge) => {
                let active_server_ids = server_ids(&next_servers);
                let active_tool_count = next_bridge
                    .as_ref()
                    .map(|bridge| bridge.registered_tool_names().len())
                    .unwrap_or(0);
                let report = build_reload_report(
                    self.config.enabled,
                    previous_server_ids,
                    active_server_ids.clone(),
                    previous_tool_count,
                    active_tool_count,
                );
                self.bridge = next_bridge;
                self.active_servers = next_servers;
                Ok(report)
            }
            Err(source) => {
                let rollback = McpBridgeRuntime::start_with_servers(
                    &self.config,
                    previous_servers.clone(),
                    tool_registry,
                );
                match rollback {
                    Ok(bridge) => {
                        self.bridge = bridge;
                        self.active_servers = previous_servers;
                        Err(McpRuntimeManagerError::ReloadFailed {
                            reload_error: source,
                            rollback_source: None,
                        })
                    }
                    Err(rollback_source) => {
                        self.bridge = None;
                        self.active_servers.clear();
                        Err(McpRuntimeManagerError::ReloadFailed {
                            reload_error: source,
                            rollback_source: Some(rollback_source),
                        })
                    }
                }
            }
        }
    }

    pub(crate) fn shutdown(
        &mut self,
        tool_registry: &mut ToolRegistry,
    ) -> Result<(), McpRuntimeManagerError> {
        let registered_tools = self.stop_bridge();
        unregister_runtime_tools(tool_registry, &registered_tools)?;
        self.active_servers.clear();
        Ok(())
    }

    pub(crate) fn registered_tool_count(&self) -> usize {
        self.bridge
            .as_ref()
            .map(|bridge| bridge.registered_tool_names().len())
            .unwrap_or(0)
    }

    pub(crate) fn status_snapshot(&self) -> Option<McpBridgeStatusSnapshot> {
        self.bridge
            .as_ref()
            .and_then(McpBridgeRuntime::status_snapshot)
    }

    #[allow(dead_code)]
    pub(crate) fn active_server_ids(&self) -> Vec<String> {
        server_ids(&self.active_servers)
    }

    fn stop_bridge(&mut self) -> Vec<String> {
        let registered_tools = self
            .bridge
            .as_ref()
            .map(|bridge| bridge.registered_tool_names().to_vec())
            .unwrap_or_default();
        if let Some(mut bridge) = self.bridge.take() {
            bridge.shutdown();
        }
        registered_tools
    }
}

fn effective_enabled_servers(
    config: &McpConfig,
    managed_registry: &crate::mcp::registry::ManagedMcpRegistry,
) -> Vec<McpServerConfig> {
    if !config.enabled {
        return Vec::new();
    }

    managed_registry.globally_enabled_server_configs()
}

fn unregister_runtime_tools(
    tool_registry: &mut ToolRegistry,
    tool_names: &[String],
) -> Result<(), McpRuntimeManagerError> {
    for tool_name in tool_names {
        if tool_registry.get(tool_name).is_none() {
            continue;
        }
        tool_registry.unregister(tool_name).map_err(|detail| {
            McpRuntimeManagerError::ToolUnregister {
                tool_name: tool_name.clone(),
                detail,
            }
        })?;
    }

    Ok(())
}

#[allow(dead_code)]
fn server_ids(servers: &[McpServerConfig]) -> Vec<String> {
    servers.iter().map(|server| server.id.clone()).collect()
}

#[allow(dead_code)]
fn build_reload_report(
    global_runtime_enabled: bool,
    previous_server_ids: Vec<String>,
    active_server_ids: Vec<String>,
    previous_tool_count: usize,
    active_tool_count: usize,
) -> McpRuntimeReloadReport {
    let previous_set: BTreeSet<_> = previous_server_ids.iter().cloned().collect();
    let active_set: BTreeSet<_> = active_server_ids.iter().cloned().collect();

    McpRuntimeReloadReport {
        global_runtime_enabled,
        removed_server_ids: previous_set.difference(&active_set).cloned().collect(),
        added_server_ids: active_set.difference(&previous_set).cloned().collect(),
        previous_server_ids,
        active_server_ids,
        previous_tool_count,
        active_tool_count,
    }
}

#[cfg(test)]
#[path = "tests/runtime_manager.rs"]
mod tests;
