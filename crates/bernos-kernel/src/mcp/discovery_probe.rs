use std::time::Instant;

use crate::config::McpServerConfig;
use crate::mcp::client::McpStdioClient;
use crate::mcp::models::{McpPromptDefinition, McpResourceDefinition, McpToolDefinition};

#[derive(Debug, Clone)]
pub(crate) struct McpDiscoveryProbeResult {
    pub(crate) latency_ms: u64,
    pub(crate) tools: Vec<McpToolDefinition>,
    pub(crate) prompts: Vec<McpPromptDefinition>,
    pub(crate) resources: Vec<McpResourceDefinition>,
}

pub(crate) fn probe_server(config: &McpServerConfig) -> Result<McpDiscoveryProbeResult, String> {
    let started_at = Instant::now();
    let mut client = McpStdioClient::connect(config)?;
    let initialize = client.initialize()?;
    let tools = client.list_tools()?;
    let prompts = client
        .list_prompts(&initialize.capabilities)
        .unwrap_or_default();
    let resources = client
        .list_resources(&initialize.capabilities)
        .unwrap_or_default();

    Ok(McpDiscoveryProbeResult {
        latency_ms: started_at.elapsed().as_millis().min(u64::MAX as u128) as u64,
        tools,
        prompts,
        resources,
    })
}
