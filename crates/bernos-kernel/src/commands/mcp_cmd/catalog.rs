use bernos_control_models::{
    KernelEvent, ManagedMcpCatalogImportRequest, ManagedMcpManualServerCreateRequest,
    ManagedMcpServerMutationResult, McpCatalogProviderListResult, McpCatalogSearchRequest,
    McpCatalogSearchResult,
};
use bernos_protocol::ControlErrorCode;

use crate::config::McpTrustLevel;
use crate::diagnostics::audit::{self, AuditContext};
use crate::mcp::catalog::models::{
    McpCatalogSearchQuery, McpCatalogSearchResponse, McpCatalogServerPackage,
};
use crate::mcp::catalog::service;
use crate::mcp::registry::capabilities::normalize_capability_category;
use crate::mcp::registry::import::{normalize_managed_server_id, ManagedMcpImportSpec};
use crate::mcp::registry::manual::ManagedMcpManualSpec;
use crate::mcp::registry::models::{
    ManagedMcpApprovalPolicy, ManagedMcpGlobalState, ManagedMcpRootsPolicy,
};
use crate::protocol;

use super::{
    decode_payload, ensure_mcp_admin_allowed, log_event, normalize_env_map,
    normalize_optional_text, normalize_optional_tool_name, normalize_tool_names,
    normalize_transport, McpCommandContext,
};

struct NormalizedCatalogImport {
    provider_id: String,
    package_id: String,
    version: Option<String>,
    spec: ManagedMcpImportSpec,
}

pub(crate) fn handle_list_mcp_catalog_providers(
    ctx: McpCommandContext<'_>,
    payload: &[u8],
) -> Vec<u8> {
    let mut ctx = ctx;
    if let Some(response) = ensure_mcp_admin_allowed(&mut ctx, "LIST_MCP_CATALOG_PROVIDERS") {
        return response;
    }

    if !String::from_utf8_lossy(payload).trim().is_empty() {
        return protocol::response_protocol_err_typed(
            ctx.client,
            ctx.request_id,
            ControlErrorCode::ListMcpCatalogProvidersInvalid,
            protocol::schema::ERROR,
            "LIST_MCP_CATALOG_PROVIDERS does not accept a payload.",
        );
    }

    let result = McpCatalogProviderListResult {
        providers: service::provider_descriptors()
            .into_iter()
            .map(|provider| bernos_control_models::McpCatalogProviderView {
                provider_id: provider.provider_id,
                label: provider.label,
                description: provider.description,
                official: provider.official,
            })
            .collect(),
    };
    let payload_json =
        serde_json::to_string(&result).expect("McpCatalogProviderListResult serializable");
    protocol::response_protocol_ok(
        ctx.client,
        ctx.request_id,
        "LIST_MCP_CATALOG_PROVIDERS",
        protocol::schema::LIST_MCP_CATALOG_PROVIDERS,
        &result,
        Some(&payload_json),
    )
}

pub(crate) fn handle_search_mcp_catalog(ctx: McpCommandContext<'_>, payload: &[u8]) -> Vec<u8> {
    handle_search_mcp_catalog_with(ctx, payload, |storage, provider_id, query| {
        service::search_builtin_catalog(storage, provider_id, query).map_err(|err| err.to_string())
    })
}

pub(super) fn handle_search_mcp_catalog_with<F>(
    ctx: McpCommandContext<'_>,
    payload: &[u8],
    search_catalog: F,
) -> Vec<u8>
where
    F: FnOnce(
        &mut crate::storage::StorageService,
        &str,
        &McpCatalogSearchQuery,
    ) -> Result<McpCatalogSearchResponse, String>,
{
    let mut ctx = ctx;
    if let Some(response) = ensure_mcp_admin_allowed(&mut ctx, "SEARCH_MCP_CATALOG") {
        return response;
    }

    let request = match decode_payload::<McpCatalogSearchRequest>(
        &mut ctx,
        payload,
        ControlErrorCode::SearchMcpCatalogInvalid,
        "SEARCH_MCP_CATALOG",
    ) {
        Ok(value) => value,
        Err(response) => return response,
    };
    let (provider_id, query) = match normalize_search_request(request) {
        Ok(value) => value,
        Err(detail) => {
            return protocol::response_protocol_err_typed(
                ctx.client,
                ctx.request_id,
                ControlErrorCode::SearchMcpCatalogInvalid,
                protocol::schema::ERROR,
                &detail,
            );
        }
    };

    let response = match search_catalog(ctx.storage, &provider_id, &query) {
        Ok(response) => response,
        Err(detail) => {
            return protocol::response_protocol_err_typed(
                ctx.client,
                ctx.request_id,
                ControlErrorCode::SearchMcpCatalogFailed,
                protocol::schema::ERROR,
                &detail,
            );
        }
    };
    let result = McpCatalogSearchResult {
        provider_id: provider_id.clone(),
        packages: response
            .packages
            .iter()
            .map(crate::mcp::view::catalog_package_view)
            .collect(),
        next_cursor: response.next_cursor,
        count: response.count,
    };
    let payload_json = serde_json::to_string(&result).expect("McpCatalogSearchResult serializable");
    protocol::response_protocol_ok(
        ctx.client,
        ctx.request_id,
        "SEARCH_MCP_CATALOG",
        protocol::schema::SEARCH_MCP_CATALOG,
        &result,
        Some(&payload_json),
    )
}

pub(crate) fn handle_import_mcp_catalog_server(
    ctx: McpCommandContext<'_>,
    payload: &[u8],
) -> Vec<u8> {
    handle_import_mcp_catalog_server_with(
        ctx,
        payload,
        |storage, provider_id, package_id, version| {
            service::fetch_builtin_package(storage, provider_id, package_id, version)
                .map_err(|err| err.to_string())
        },
    )
}

pub(super) fn handle_import_mcp_catalog_server_with<F>(
    ctx: McpCommandContext<'_>,
    payload: &[u8],
    fetch_package: F,
) -> Vec<u8>
where
    F: FnOnce(
        &mut crate::storage::StorageService,
        &str,
        &str,
        Option<&str>,
    ) -> Result<McpCatalogServerPackage, String>,
{
    let mut ctx = ctx;
    if let Some(response) = ensure_mcp_admin_allowed(&mut ctx, "IMPORT_MCP_CATALOG_SERVER") {
        return response;
    }

    let request = match decode_payload::<ManagedMcpCatalogImportRequest>(
        &mut ctx,
        payload,
        ControlErrorCode::ImportMcpCatalogServerInvalid,
        "IMPORT_MCP_CATALOG_SERVER",
    ) {
        Ok(value) => value,
        Err(response) => return response,
    };
    let normalized = match normalize_catalog_import_request(request) {
        Ok(value) => value,
        Err(detail) => {
            return protocol::response_protocol_err_typed(
                ctx.client,
                ctx.request_id,
                ControlErrorCode::ImportMcpCatalogServerInvalid,
                protocol::schema::ERROR,
                &detail,
            );
        }
    };

    let package = match fetch_package(
        ctx.storage,
        &normalized.provider_id,
        &normalized.package_id,
        normalized.version.as_deref(),
    ) {
        Ok(package) => package,
        Err(detail) => {
            audit::record(
                ctx.storage,
                audit::MCP_CATALOG_SERVER_IMPORT_FAILED,
                format!(
                    "provider_id={} package_id={} {detail}",
                    normalized.provider_id, normalized.package_id
                ),
                AuditContext::default(),
            );
            return protocol::response_protocol_err_typed(
                ctx.client,
                ctx.request_id,
                ControlErrorCode::ImportMcpCatalogServerFailed,
                protocol::schema::ERROR,
                &detail,
            );
        }
    };

    let created = match ctx.managed_mcp_registry.import_registry_package(
        ctx.storage,
        &package,
        &normalized.spec,
    ) {
        Ok(record) => record,
        Err(err) => {
            audit::record(
                ctx.storage,
                audit::MCP_CATALOG_SERVER_IMPORT_FAILED,
                format!(
                    "provider_id={} package_id={} {err}",
                    normalized.provider_id, normalized.package_id
                ),
                AuditContext::default(),
            );
            return protocol::response_protocol_err_typed(
                ctx.client,
                ctx.request_id,
                ControlErrorCode::ImportMcpCatalogServerFailed,
                protocol::schema::ERROR,
                &err.to_string(),
            );
        }
    };

    let result = ManagedMcpServerMutationResult {
        server: crate::mcp::view::managed_server_view(created),
    };
    audit::record(
        ctx.storage,
        audit::MCP_CATALOG_SERVER_IMPORTED,
        format!(
            "provider_id={} package_id={} server_id={} global_state={}",
            normalized.provider_id,
            normalized.package_id,
            result.server.server_id,
            result.server.default_global_state
        ),
        AuditContext::default(),
    );
    ctx.pending_events.push(KernelEvent::LobbyChanged {
        reason: "managed_mcp_server_imported".to_string(),
    });
    log_event(
        "managed_mcp_server_imported",
        ctx.client_id,
        None,
        &result.server.server_id,
    );

    let payload_json =
        serde_json::to_string(&result).expect("ManagedMcpServerMutationResult serializable");
    protocol::response_protocol_ok(
        ctx.client,
        ctx.request_id,
        "IMPORT_MCP_CATALOG_SERVER",
        protocol::schema::IMPORT_MCP_CATALOG_SERVER,
        &result,
        Some(&payload_json),
    )
}

pub(crate) fn handle_create_managed_mcp_server(
    ctx: McpCommandContext<'_>,
    payload: &[u8],
) -> Vec<u8> {
    let mut ctx = ctx;
    if let Some(response) = ensure_mcp_admin_allowed(&mut ctx, "CREATE_MANAGED_MCP_SERVER") {
        return response;
    }

    let request = match decode_payload::<ManagedMcpManualServerCreateRequest>(
        &mut ctx,
        payload,
        ControlErrorCode::CreateManagedMcpServerInvalid,
        "CREATE_MANAGED_MCP_SERVER",
    ) {
        Ok(value) => value,
        Err(response) => return response,
    };
    let normalized = match normalize_manual_create_request(request) {
        Ok(value) => value,
        Err(detail) => {
            return protocol::response_protocol_err_typed(
                ctx.client,
                ctx.request_id,
                ControlErrorCode::CreateManagedMcpServerInvalid,
                protocol::schema::ERROR,
                &detail,
            );
        }
    };

    let created = match ctx
        .managed_mcp_registry
        .create_manual_server(ctx.storage, &normalized)
    {
        Ok(record) => record,
        Err(err) => {
            audit::record(
                ctx.storage,
                audit::MCP_MANAGED_SERVER_CREATE_FAILED,
                format!("server_id={} {err}", normalized.server_id),
                AuditContext::default(),
            );
            return protocol::response_protocol_err_typed(
                ctx.client,
                ctx.request_id,
                ControlErrorCode::CreateManagedMcpServerFailed,
                protocol::schema::ERROR,
                &err.to_string(),
            );
        }
    };

    let result = ManagedMcpServerMutationResult {
        server: crate::mcp::view::managed_server_view(created),
    };
    audit::record(
        ctx.storage,
        audit::MCP_MANAGED_SERVER_CREATED,
        format!(
            "server_id={} global_state={} trust_policy={} approval_policy={}",
            result.server.server_id,
            result.server.default_global_state,
            result.server.trust_policy,
            result.server.approval_policy
        ),
        AuditContext::default(),
    );
    ctx.pending_events.push(KernelEvent::LobbyChanged {
        reason: "managed_mcp_server_created".to_string(),
    });
    log_event(
        "managed_mcp_server_created",
        ctx.client_id,
        None,
        &result.server.server_id,
    );

    let payload_json =
        serde_json::to_string(&result).expect("ManagedMcpServerMutationResult serializable");
    protocol::response_protocol_ok(
        ctx.client,
        ctx.request_id,
        "CREATE_MANAGED_MCP_SERVER",
        protocol::schema::CREATE_MANAGED_MCP_SERVER,
        &result,
        Some(&payload_json),
    )
}

fn normalize_search_request(
    request: McpCatalogSearchRequest,
) -> Result<(String, McpCatalogSearchQuery), String> {
    let provider_id = request.provider_id.trim().to_string();
    if provider_id.is_empty() {
        return Err("catalog search requires a non-empty provider_id".to_string());
    }

    let limit = request.limit.unwrap_or(20);
    if limit == 0 {
        return Err("catalog search limit must be at least 1".to_string());
    }

    Ok((
        provider_id,
        McpCatalogSearchQuery {
            search: normalize_optional_text(request.search),
            cursor: normalize_optional_text(request.cursor),
            limit,
            version: normalize_optional_text(request.version),
        },
    ))
}

fn normalize_catalog_import_request(
    request: ManagedMcpCatalogImportRequest,
) -> Result<NormalizedCatalogImport, String> {
    let provider_id = request.provider_id.trim().to_string();
    if provider_id.is_empty() {
        return Err("catalog import requires a non-empty provider_id".to_string());
    }
    let package_id = request.package_id.trim().to_string();
    if package_id.is_empty() {
        return Err("catalog import requires a non-empty package_id".to_string());
    }

    Ok(NormalizedCatalogImport {
        provider_id,
        package_id,
        version: normalize_optional_text(request.version),
        spec: ManagedMcpImportSpec {
            server_id: Some(
                normalize_managed_server_id(&request.server_id).map_err(|err| err.to_string())?,
            ),
            display_name: normalize_optional_text(request.display_name),
            description: normalize_optional_text(request.description),
            tool_prefix: normalize_optional_tool_name(request.tool_prefix, "tool_prefix")?,
            exposed_tools: normalize_tool_names(request.exposed_tools, "exposed_tools")?,
            default_allowlisted: request.default_allowlisted,
            default_global_state: Some(
                request
                    .default_global_state
                    .parse::<ManagedMcpGlobalState>()?,
            ),
            trust_policy: Some(request.trust_policy.parse::<McpTrustLevel>()?),
            approval_policy: Some(
                request
                    .approval_policy
                    .parse::<ManagedMcpApprovalPolicy>()?,
            ),
            roots_policy: Some(request.roots_policy.parse::<ManagedMcpRootsPolicy>()?),
            capability_categories: normalize_capability_categories(request.capability_categories)?,
            transport_env: normalize_env_map(request.transport_env)?,
        },
    })
}

fn normalize_manual_create_request(
    request: ManagedMcpManualServerCreateRequest,
) -> Result<ManagedMcpManualSpec, String> {
    let display_name = request.display_name.trim().to_string();
    if display_name.is_empty() {
        return Err("manual MCP server display_name cannot be empty".to_string());
    }

    Ok(ManagedMcpManualSpec {
        server_id: normalize_managed_server_id(&request.server_id)
            .map_err(|err| err.to_string())?,
        display_name,
        description: normalize_optional_text(request.description),
        transport: normalize_transport(request.transport)?,
        trust_policy: request.trust_policy.parse::<McpTrustLevel>()?,
        approval_policy: request
            .approval_policy
            .parse::<ManagedMcpApprovalPolicy>()?,
        roots_policy: request.roots_policy.parse::<ManagedMcpRootsPolicy>()?,
        default_global_state: request
            .default_global_state
            .parse::<ManagedMcpGlobalState>()?,
        tool_prefix: normalize_optional_tool_name(request.tool_prefix, "tool_prefix")?,
        exposed_tools: normalize_tool_names(request.exposed_tools, "exposed_tools")?,
        default_allowlisted: request.default_allowlisted,
        capability_categories: normalize_capability_categories(request.capability_categories)?
            .unwrap_or_default(),
    })
}

pub(super) fn normalize_capability_categories(
    values: Vec<String>,
) -> Result<Option<Vec<String>>, String> {
    let mut normalized = Vec::new();
    for value in values {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            continue;
        }
        let canonical = normalize_capability_category(trimmed).ok_or_else(|| {
            format!("unsupported capability category '{trimmed}' in managed MCP configuration")
        })?;
        let canonical = canonical.to_string();
        if !normalized.contains(&canonical) {
            normalized.push(canonical);
        }
    }

    if normalized.is_empty() {
        Ok(None)
    } else {
        Ok(Some(normalized))
    }
}
