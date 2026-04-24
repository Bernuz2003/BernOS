import { invoke } from "@tauri-apps/api/core";

import type {
  ManagedMcpCatalogImportRequest,
  ManagedMcpManualServerCreateRequest,
  ManagedMcpServerTestResult,
  ManagedMcpServerUpdateRequest,
  McpCatalogPackage,
  McpCatalogProvider,
  McpCatalogSearchRequest,
  McpCatalogSearchResult,
  McpDiscoveredTool,
  McpPrompt,
  McpResource,
} from "./index";

export async function listMcpCatalogProviders(): Promise<McpCatalogProvider[]> {
  const result = await invoke<any>("list_mcp_catalog_providers");
  return result.providers.map(mapCatalogProvider);
}

export async function searchMcpCatalog(
  request: McpCatalogSearchRequest,
): Promise<McpCatalogSearchResult> {
  const result = await invoke<any>("search_mcp_catalog", {
    payload: JSON.stringify({
      provider_id: request.providerId,
      search: request.search,
      cursor: request.cursor,
      limit: request.limit,
      version: request.version,
    }),
  });

  return {
    providerId: result.provider_id,
    nextCursor: result.next_cursor,
    count: result.count,
    packages: result.packages.map(mapCatalogPackage),
  };
}

export async function importMcpCatalogServer(
  request: ManagedMcpCatalogImportRequest,
): Promise<void> {
  await invoke("import_mcp_catalog_server", {
    payload: JSON.stringify({
      provider_id: request.providerId,
      package_id: request.packageId,
      server_id: request.serverId,
      version: request.version,
      display_name: request.displayName,
      description: request.description,
      tool_prefix: request.toolPrefix,
      exposed_tools: request.exposedTools,
      default_allowlisted: request.defaultAllowlisted,
      default_global_state: request.defaultGlobalState,
      trust_policy: request.trustPolicy,
      approval_policy: request.approvalPolicy,
      roots_policy: request.rootsPolicy,
      capability_categories: request.capabilityCategories,
      transport_env: request.transportEnv,
    }),
  });
}

export async function createManagedMcpServer(
  request: ManagedMcpManualServerCreateRequest,
): Promise<void> {
  await invoke("create_managed_mcp_server", {
    payload: JSON.stringify({
      server_id: request.serverId,
      display_name: request.displayName,
      description: request.description,
      transport: {
        kind: request.transport.kind,
        command: request.transport.command,
        args: request.transport.args,
        cwd: request.transport.cwd,
        env: request.transport.env,
        timeout_ms: request.transport.timeoutMs,
      },
      trust_policy: request.trustPolicy,
      approval_policy: request.approvalPolicy,
      roots_policy: request.rootsPolicy,
      default_global_state: request.defaultGlobalState,
      tool_prefix: request.toolPrefix,
      exposed_tools: request.exposedTools,
      default_allowlisted: request.defaultAllowlisted,
      capability_categories: request.capabilityCategories,
    }),
  });
}

export async function updateManagedMcpServer(
  request: ManagedMcpServerUpdateRequest,
): Promise<void> {
  await invoke("update_managed_mcp_server", {
    payload: JSON.stringify({
      server_id: request.serverId,
      display_name: request.displayName,
      description: request.description,
      transport: {
        kind: request.transport.kind,
        command: request.transport.command,
        args: request.transport.args,
        cwd: request.transport.cwd,
        env: request.transport.env,
        timeout_ms: request.transport.timeoutMs,
      },
      trust_policy: request.trustPolicy,
      approval_policy: request.approvalPolicy,
      roots_policy: request.rootsPolicy,
      default_global_state: request.defaultGlobalState,
      tool_prefix: request.toolPrefix,
      exposed_tools: request.exposedTools,
      default_allowlisted: request.defaultAllowlisted,
      capability_categories: request.capabilityCategories,
    }),
  });
}

export async function removeManagedMcpServer(serverId: string): Promise<void> {
  await invoke("remove_managed_mcp_server", { serverId });
}

export async function reloadMcpRuntime(): Promise<void> {
  await invoke("reload_mcp_runtime");
}

export async function testManagedMcpServer(
  serverId: string,
): Promise<ManagedMcpServerTestResult> {
  const result = await invoke<any>("test_managed_mcp_server", { serverId });
  return {
    serverId: result.server_id,
    displayName: result.display_name,
    reachable: result.reachable,
    testedAtMs: result.tested_at_ms,
    detail: result.detail,
    toolCount: result.tool_count,
    promptCount: result.prompt_count,
    resourceCount: result.resource_count,
    latencyMs: result.latency_ms,
    discoveredTools: arrayOrEmpty(result.discovered_tools).map(mapDiscoveredTool),
    prompts: arrayOrEmpty(result.prompts).map(mapPrompt),
    resources: arrayOrEmpty(result.resources).map(mapResource),
  };
}

function arrayOrEmpty<T>(value: T[] | null | undefined): T[] {
  return Array.isArray(value) ? value : [];
}

function mapDiscoveredTool(tool: any): McpDiscoveredTool {
  return {
    bernosToolName: tool.bernos_tool_name,
    targetName: tool.target_name,
    title: tool.title,
    description: tool.description,
    dangerous: tool.dangerous,
    defaultAllowlisted: tool.default_allowlisted,
    approvalRequired: tool.approval_required,
    readOnlyHint: tool.read_only_hint,
    destructiveHint: tool.destructive_hint,
    idempotentHint: tool.idempotent_hint,
    openWorldHint: tool.open_world_hint,
  };
}

function mapPrompt(prompt: any): McpPrompt {
  return {
    name: prompt.name,
    title: prompt.title,
    description: prompt.description,
  };
}

function mapResource(resource: any): McpResource {
  return {
    name: resource.name,
    title: resource.title,
    uri: resource.uri,
    description: resource.description,
    mimeType: resource.mime_type,
  };
}

function mapCatalogProvider(provider: any): McpCatalogProvider {
  return {
    providerId: provider.provider_id,
    label: provider.label,
    description: provider.description,
    official: provider.official,
  };
}

function mapCatalogPackage(pkg: any): McpCatalogPackage {
  return {
    providerId: pkg.provider_id,
    packageId: pkg.package_id,
    canonicalSourceUrl: pkg.canonical_source_url,
    displayName: pkg.display_name,
    description: pkg.description,
    transportKind: pkg.transport_kind,
    installTemplate: pkg.install_template
      ? {
          transport: {
            kind: pkg.install_template.transport.kind,
            command: pkg.install_template.transport.command,
            args: pkg.install_template.transport.args,
            cwd: pkg.install_template.transport.cwd,
            env: pkg.install_template.transport.env,
          },
          readmeUrl: pkg.install_template.readme_url,
        }
      : null,
    envRequirements: pkg.env_requirements.map((field: any) => ({
      key: field.key,
      description: field.description,
      required: field.required,
    })),
    authRequirements: pkg.auth_requirements.map((field: any) => ({
      key: field.key,
      description: field.description,
      required: field.required,
    })),
    declaredTools: pkg.declared_tools.map((tool: any) => ({
      name: tool.name,
      title: tool.title,
      description: tool.description,
    })),
    declaredResources: pkg.declared_resources,
    declaredPrompts: pkg.declared_prompts,
    recommendedCapabilityCategories: pkg.recommended_capability_categories,
  };
}
