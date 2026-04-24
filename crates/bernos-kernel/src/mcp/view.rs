use bernos_control_models::{
    ManagedMcpCapabilityBindingView, ManagedMcpLastTestResultView, ManagedMcpServerView,
    ManagedMcpTransportConfigView, McpCatalogInstallTemplateView, McpCatalogPackageView,
    McpCatalogToolView, McpCatalogTransportTemplateView, McpDiscoveredToolView, McpPromptView,
    McpRequirementFieldView, McpResourceView,
};

use crate::config::{McpServerConfig, McpTransportConfig, McpTrustLevel};
use crate::mcp::catalog::models::{
    McpCatalogInstallTemplate, McpCatalogServerPackage, McpCatalogToolSummary,
    McpCatalogTransportTemplate,
};
use crate::mcp::models::{McpPromptDefinition, McpResourceDefinition, McpToolDefinition};
use crate::mcp::registry::models::{
    ManagedMcpDiscoveredToolPreview, ManagedMcpPromptPreview, ManagedMcpResourcePreview,
    ManagedMcpServerRecord, ManagedMcpTestResult,
};
use crate::tools::invocation::normalize_tool_name;

pub(crate) fn managed_server_view(server: &ManagedMcpServerRecord) -> ManagedMcpServerView {
    ManagedMcpServerView {
        server_id: server.server_id.clone(),
        source_kind: server.source_kind.as_str().to_string(),
        provider_id: server.provider_id.clone(),
        package_ref: server.package_ref.clone(),
        display_name: server.display_name.clone(),
        description: server.description.clone(),
        transport_kind: server.transport.kind().to_string(),
        transport: managed_transport_view(&server.transport),
        trust_policy: server.trust_policy.as_str().to_string(),
        approval_policy: server.approval_policy.as_str().to_string(),
        roots_policy: server.roots_policy.as_str().to_string(),
        default_global_state: server.default_global_state.as_str().to_string(),
        discovery_status: server.discovery_status.as_str().to_string(),
        tool_prefix: server.tool_prefix.clone(),
        exposed_tools: server.exposed_tools.clone(),
        default_allowlisted: server.default_allowlisted,
        env_requirements: server
            .env_requirements
            .iter()
            .map(|field| McpRequirementFieldView {
                key: field.key.clone(),
                description: field.description.clone(),
                required: field.required,
            })
            .collect(),
        auth_requirements: server
            .auth_requirements
            .iter()
            .map(|field| McpRequirementFieldView {
                key: field.key.clone(),
                description: field.description.clone(),
                required: field.required,
            })
            .collect(),
        last_test_result: server
            .last_test_result
            .as_ref()
            .map(managed_test_result_view),
        capability_bindings: server
            .capability_bindings
            .iter()
            .map(|binding| ManagedMcpCapabilityBindingView {
                category: binding.category.clone(),
                preview_label: binding.preview_label.clone(),
                tool_subset: binding.tool_subset.clone(),
            })
            .collect(),
        created_at_ms: server.created_at_ms,
        updated_at_ms: server.updated_at_ms,
    }
}

pub(crate) fn managed_test_result_view(
    result: &ManagedMcpTestResult,
) -> ManagedMcpLastTestResultView {
    ManagedMcpLastTestResultView {
        reachable: result.reachable(),
        tested_at_ms: result.tested_at_ms,
        detail: result.detail.clone(),
        tool_count: result.tool_count,
        prompt_count: result.prompt_count,
        resource_count: result.resource_count,
        latency_ms: result.latency_ms,
        discovered_tools: result
            .discovered_tools
            .iter()
            .map(managed_discovered_tool_view)
            .collect(),
        prompts: result.prompts.iter().map(managed_prompt_view).collect(),
        resources: result.resources.iter().map(managed_resource_view).collect(),
    }
}

pub(crate) fn discovered_tool_preview(
    config: &McpServerConfig,
    tool: &McpToolDefinition,
    default_allowlisted: bool,
    approval_required: bool,
    trust_level: &McpTrustLevel,
) -> Option<ManagedMcpDiscoveredToolPreview> {
    Some(ManagedMcpDiscoveredToolPreview {
        bernos_tool_name: build_bernos_tool_name(config, tool)?,
        target_name: tool.name.clone(),
        title: tool.title.clone(),
        description: tool.description.clone(),
        dangerous: is_tool_dangerous(tool, trust_level),
        default_allowlisted,
        approval_required,
        read_only_hint: tool.annotations.read_only_hint,
        destructive_hint: tool.annotations.destructive_hint,
        idempotent_hint: tool.annotations.idempotent_hint,
        open_world_hint: tool.annotations.open_world_hint,
    })
}

pub(crate) fn managed_discovered_tool_view(
    tool: &ManagedMcpDiscoveredToolPreview,
) -> McpDiscoveredToolView {
    McpDiscoveredToolView {
        bernos_tool_name: tool.bernos_tool_name.clone(),
        target_name: tool.target_name.clone(),
        title: tool.title.clone(),
        description: tool.description.clone(),
        dangerous: tool.dangerous,
        default_allowlisted: tool.default_allowlisted,
        approval_required: tool.approval_required,
        read_only_hint: tool.read_only_hint,
        destructive_hint: tool.destructive_hint,
        idempotent_hint: tool.idempotent_hint,
        open_world_hint: tool.open_world_hint,
    }
}

pub(crate) fn prompt_preview(prompt: &McpPromptDefinition) -> ManagedMcpPromptPreview {
    ManagedMcpPromptPreview {
        name: prompt.name.clone(),
        title: prompt.title.clone(),
        description: prompt.description.clone(),
    }
}

pub(crate) fn managed_prompt_view(prompt: &ManagedMcpPromptPreview) -> McpPromptView {
    McpPromptView {
        name: prompt.name.clone(),
        title: prompt.title.clone(),
        description: prompt.description.clone(),
    }
}

pub(crate) fn resource_preview(resource: &McpResourceDefinition) -> ManagedMcpResourcePreview {
    ManagedMcpResourcePreview {
        name: resource.name.clone(),
        title: resource.title.clone(),
        uri: resource.uri.clone(),
        description: resource.description.clone(),
        mime_type: resource.mime_type.clone(),
    }
}

pub(crate) fn managed_resource_view(resource: &ManagedMcpResourcePreview) -> McpResourceView {
    McpResourceView {
        name: resource.name.clone(),
        title: resource.title.clone(),
        uri: resource.uri.clone(),
        description: resource.description.clone(),
        mime_type: resource.mime_type.clone(),
    }
}

pub(crate) fn catalog_package_view(package: &McpCatalogServerPackage) -> McpCatalogPackageView {
    McpCatalogPackageView {
        provider_id: package.provider_id.clone(),
        package_id: package.package_id.clone(),
        canonical_source_url: package.canonical_source_url.clone(),
        display_name: package.display_name.clone(),
        description: package.description.clone(),
        transport_kind: package.transport_kind.clone(),
        install_template: package
            .install_template
            .as_ref()
            .map(catalog_install_template_view),
        env_requirements: package
            .env_requirements
            .iter()
            .map(|field| McpRequirementFieldView {
                key: field.key.clone(),
                description: field.description.clone(),
                required: field.required,
            })
            .collect(),
        auth_requirements: package
            .auth_requirements
            .iter()
            .map(|field| McpRequirementFieldView {
                key: field.key.clone(),
                description: field.description.clone(),
                required: field.required,
            })
            .collect(),
        declared_tools: package
            .declared_tools
            .iter()
            .map(catalog_tool_view)
            .collect(),
        declared_resources: package.declared_resources.clone(),
        declared_prompts: package.declared_prompts.clone(),
        recommended_capability_categories: package.recommended_capability_categories.clone(),
    }
}

fn managed_transport_view(transport: &McpTransportConfig) -> ManagedMcpTransportConfigView {
    match transport {
        McpTransportConfig::Stdio {
            command,
            args,
            cwd,
            env,
            timeout_ms,
        } => ManagedMcpTransportConfigView::Stdio {
            command: command.clone(),
            args: args.clone(),
            cwd: cwd.as_ref().map(|path| path.to_string_lossy().into_owned()),
            env: env.clone(),
            timeout_ms: *timeout_ms,
        },
    }
}

fn catalog_transport_template_view(
    transport: &McpCatalogTransportTemplate,
) -> McpCatalogTransportTemplateView {
    McpCatalogTransportTemplateView {
        kind: transport.kind.clone(),
        command: transport.command.clone(),
        args: transport.args.clone(),
        cwd: transport.cwd.clone(),
        env: transport.env.clone(),
    }
}

fn catalog_install_template_view(
    template: &McpCatalogInstallTemplate,
) -> McpCatalogInstallTemplateView {
    McpCatalogInstallTemplateView {
        transport: catalog_transport_template_view(&template.transport),
        readme_url: template.readme_url.clone(),
    }
}

fn catalog_tool_view(tool: &McpCatalogToolSummary) -> McpCatalogToolView {
    McpCatalogToolView {
        name: tool.name.clone(),
        title: tool.title.clone(),
        description: tool.description.clone(),
    }
}

fn build_bernos_tool_name(config: &McpServerConfig, tool: &McpToolDefinition) -> Option<String> {
    let prefix = config.tool_prefix.as_deref().unwrap_or(&config.id);
    normalize_tool_name(&format!("{prefix}.{}", tool.name)).ok()
}

fn is_tool_dangerous(tool: &McpToolDefinition, trust_level: &McpTrustLevel) -> bool {
    match trust_level {
        McpTrustLevel::Trusted => {
            !tool.annotations.read_only_hint
                || tool.annotations.destructive_hint
                || tool.annotations.open_world_hint
        }
        McpTrustLevel::Untrusted => true,
    }
}
