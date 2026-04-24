use std::fs;

use bernos_control_models::{
    KernelEvent, ManagedMcpCatalogImportRequest, ManagedMcpManualServerCreateRequest,
    ManagedMcpServerUpdateRequest, ManagedMcpTransportConfigView, McpCatalogSearchRequest,
};
use bernos_protocol::ControlErrorCode;

use super::*;
use crate::config::KernelConfig;
use crate::mcp::catalog::models::{
    McpCatalogInstallTemplate, McpCatalogRequirementField, McpCatalogSearchResponse,
    McpCatalogServerPackage, McpCatalogToolSummary, McpCatalogTransportTemplate,
};
use crate::mcp::registry::models::ManagedMcpTestResult;
use crate::mcp::registry::ManagedMcpRegistry;
use crate::mcp::runtime_manager::McpRuntimeManager;
use crate::mcp::test_support::{
    discovery_only_stdio_server_script, open_storage, stdio_server_config, test_client,
    unique_temp_dir, write_server_script,
};
use crate::tool_registry::ToolRegistry;

#[test]
fn reload_mcp_runtime_requires_negotiated_admin_capability() {
    let temp_dir = unique_temp_dir("bernos-mcp-cmd-capability");
    fs::create_dir_all(&temp_dir).expect("create temp dir");
    let script_path = write_server_script(
        &temp_dir,
        "alpha-mcp.sh",
        &discovery_only_stdio_server_script("alpha"),
    );
    let server = stdio_server_config("alpha", &script_path, &temp_dir);
    let mut storage = open_storage(&temp_dir.join("capability.db"));
    let mut managed_registry =
        ManagedMcpRegistry::load(&mut storage, &[server]).expect("load managed registry");
    let mut tool_registry = ToolRegistry::with_builtins();
    let mut manager = McpRuntimeManager::start(
        &kernel_config_with_mcp_enabled(),
        &managed_registry,
        &mut tool_registry,
    )
    .expect("start runtime manager");
    let mut client = test_client();
    let mut pending_events = Vec::new();

    let response = handle_reload_mcp_runtime(
        McpCommandContext {
            client: &mut client,
            request_id: "req-1",
            tool_registry: &mut tool_registry,
            storage: &mut storage,
            pending_events: &mut pending_events,
            client_id: 17,
            mcp_runtime_manager: Some(&mut manager),
            managed_mcp_registry: &mut managed_registry,
        },
        b"",
    );

    let response_text = String::from_utf8(response).expect("utf8 response");
    assert!(response_text.contains(ControlErrorCode::CapabilityRequired.as_str()));

    let _ = fs::remove_dir_all(temp_dir);
}

#[test]
fn reload_mcp_runtime_reloads_bridge_and_emits_lobby_change() {
    let alpha_dir = unique_temp_dir("bernos-mcp-cmd-alpha");
    fs::create_dir_all(&alpha_dir).expect("create alpha dir");
    let alpha_script = write_server_script(
        &alpha_dir,
        "alpha-mcp.sh",
        &discovery_only_stdio_server_script("alpha"),
    );
    let alpha_server = stdio_server_config("alpha", &alpha_script, &alpha_dir);
    let mut alpha_storage = open_storage(&alpha_dir.join("alpha.db"));
    let mut tool_registry = ToolRegistry::with_builtins();
    let alpha_registry =
        ManagedMcpRegistry::load(&mut alpha_storage, &[alpha_server]).expect("load alpha registry");
    let mut manager = McpRuntimeManager::start(
        &kernel_config_with_mcp_enabled(),
        &alpha_registry,
        &mut tool_registry,
    )
    .expect("start runtime manager");

    let beta_dir = unique_temp_dir("bernos-mcp-cmd-beta");
    fs::create_dir_all(&beta_dir).expect("create beta dir");
    let beta_script = write_server_script(
        &beta_dir,
        "beta-mcp.sh",
        &discovery_only_stdio_server_script("beta"),
    );
    let beta_server = stdio_server_config("beta", &beta_script, &beta_dir);
    let mut beta_storage = open_storage(&beta_dir.join("beta.db"));
    let mut beta_registry =
        ManagedMcpRegistry::load(&mut beta_storage, &[beta_server]).expect("load beta registry");

    let mut client = test_client();
    client.authenticated = true;
    client.negotiated_protocol_version = Some("v1".to_string());
    client
        .enabled_capabilities
        .insert("mcp_admin_v1".to_string());
    let mut pending_events = Vec::new();

    let response = handle_reload_mcp_runtime(
        McpCommandContext {
            client: &mut client,
            request_id: "req-2",
            tool_registry: &mut tool_registry,
            storage: &mut alpha_storage,
            pending_events: &mut pending_events,
            client_id: 23,
            mcp_runtime_manager: Some(&mut manager),
            managed_mcp_registry: &mut beta_registry,
        },
        b"",
    );

    let response_text = String::from_utf8(response).expect("utf8 response");
    assert!(response_text.starts_with("+OK RELOAD_MCP_RUNTIME "));
    assert!(response_text.contains("\"added_server_ids\":[\"beta\"]"));
    assert!(response_text.contains("\"removed_server_ids\":[\"alpha\"]"));
    assert!(tool_registry.get("alpha.echo").is_none());
    assert!(tool_registry.get("beta.echo").is_some());
    assert!(matches!(
        pending_events.as_slice(),
        [KernelEvent::LobbyChanged { reason }] if reason == "mcp_runtime_reloaded"
    ));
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

#[test]
fn patch_managed_mcp_server_updates_registry_fields_and_clears_stale_test_result() {
    let temp_dir = unique_temp_dir("bernos-mcp-cmd-patch");
    fs::create_dir_all(&temp_dir).expect("create temp dir");
    let script_path = write_server_script(
        &temp_dir,
        "alpha-mcp.sh",
        &discovery_only_stdio_server_script("alpha"),
    );
    let server = stdio_server_config("alpha", &script_path, &temp_dir);
    let mut storage = open_storage(&temp_dir.join("patch.db"));
    let mut managed_registry =
        ManagedMcpRegistry::load(&mut storage, &[server]).expect("load managed registry");
    managed_registry
        .update_server(&mut storage, "alpha", |record| {
            record.last_test_result = Some(ManagedMcpTestResult::success(42, 1, 0, 0, Some(7)));
            Ok(())
        })
        .expect("seed stale test result");
    let mut tool_registry = ToolRegistry::with_builtins();
    let mut client = admin_client();
    let mut pending_events = Vec::new();

    let payload = serde_json::to_vec(&ManagedMcpServerUpdateRequest {
        server_id: "alpha".to_string(),
        display_name: "Alpha Admin".to_string(),
        description: Some("Updated via admin plane".to_string()),
        transport: ManagedMcpTransportConfigView::Stdio {
            command: script_path.to_string_lossy().to_string(),
            args: vec!["--verbose".to_string()],
            cwd: Some(temp_dir.to_string_lossy().to_string()),
            env: std::collections::BTreeMap::from([(
                "ALPHA_MODE".to_string(),
                "admin".to_string(),
            )]),
            timeout_ms: 9_000,
        },
        trust_policy: "untrusted".to_string(),
        approval_policy: "approval_required".to_string(),
        roots_policy: "disabled".to_string(),
        default_global_state: "installed_disabled".to_string(),
        tool_prefix: Some("alpha_admin".to_string()),
        exposed_tools: vec!["echo".to_string()],
        default_allowlisted: true,
        capability_categories: vec!["filesystem".to_string()],
    })
    .expect("serialize update request");

    let response = handle_patch_managed_mcp_server(
        McpCommandContext {
            client: &mut client,
            request_id: "req-patch",
            tool_registry: &mut tool_registry,
            storage: &mut storage,
            pending_events: &mut pending_events,
            client_id: 31,
            mcp_runtime_manager: None,
            managed_mcp_registry: &mut managed_registry,
        },
        &payload,
    );

    let response_text = String::from_utf8(response).expect("utf8 response");
    assert!(response_text.starts_with("+OK PATCH_MANAGED_MCP_SERVER "));
    let updated = managed_registry.server("alpha").expect("updated record");
    assert_eq!(updated.display_name, "Alpha Admin");
    assert_eq!(
        updated.description.as_deref(),
        Some("Updated via admin plane")
    );
    assert_eq!(updated.trust_policy.as_str(), "untrusted");
    assert_eq!(updated.approval_policy.as_str(), "approval_required");
    assert_eq!(updated.roots_policy.as_str(), "disabled");
    assert_eq!(updated.default_global_state.as_str(), "installed_disabled");
    assert_eq!(updated.tool_prefix.as_deref(), Some("alpha_admin"));
    assert!(updated.default_allowlisted);
    assert_eq!(updated.capability_bindings.len(), 1);
    assert_eq!(
        updated.capability_bindings[0].category,
        "filesystem_extension"
    );
    assert!(updated.last_test_result.is_none());
    assert!(matches!(
        &updated.transport,
        crate::config::McpTransportConfig::Stdio {
            command,
            args,
            timeout_ms,
            ..
        } if command == &script_path.to_string_lossy().to_string()
            && args == &vec!["--verbose".to_string()]
            && *timeout_ms == 9_000
    ));
    assert!(matches!(
        pending_events.as_slice(),
        [KernelEvent::LobbyChanged { reason }] if reason == "managed_mcp_server_updated"
    ));

    let _ = fs::remove_dir_all(temp_dir);
}

#[test]
fn remove_managed_mcp_server_soft_deletes_config_seed_without_reimporting_it() {
    let temp_dir = unique_temp_dir("bernos-mcp-cmd-remove");
    fs::create_dir_all(&temp_dir).expect("create temp dir");
    let script_path = write_server_script(
        &temp_dir,
        "alpha-mcp.sh",
        &discovery_only_stdio_server_script("alpha"),
    );
    let server = stdio_server_config("alpha", &script_path, &temp_dir);
    let mut storage = open_storage(&temp_dir.join("remove.db"));
    let mut managed_registry =
        ManagedMcpRegistry::load(&mut storage, std::slice::from_ref(&server))
            .expect("load managed registry");
    let mut tool_registry = ToolRegistry::with_builtins();
    let mut client = admin_client();
    let mut pending_events = Vec::new();
    let payload = serde_json::to_vec(&serde_json::json!({ "server_id": "alpha" }))
        .expect("serialize remove request");

    let response = handle_remove_managed_mcp_server(
        McpCommandContext {
            client: &mut client,
            request_id: "req-remove",
            tool_registry: &mut tool_registry,
            storage: &mut storage,
            pending_events: &mut pending_events,
            client_id: 37,
            mcp_runtime_manager: None,
            managed_mcp_registry: &mut managed_registry,
        },
        &payload,
    );

    let response_text = String::from_utf8(response).expect("utf8 response");
    assert!(response_text.starts_with("+OK REMOVE_MANAGED_MCP_SERVER "));
    assert_eq!(managed_registry.server_count(), 0);
    assert!(managed_registry.server("alpha").is_none());
    assert!(matches!(
        pending_events.as_slice(),
        [KernelEvent::LobbyChanged { reason }] if reason == "managed_mcp_server_removed"
    ));

    let reopened = ManagedMcpRegistry::load(&mut storage, &[server]).expect("reload registry");
    assert_eq!(reopened.server_count(), 0);

    let _ = fs::remove_dir_all(temp_dir);
}

#[test]
fn test_managed_mcp_server_records_successful_probe_and_returns_preview() {
    let temp_dir = unique_temp_dir("bernos-mcp-cmd-test-ok");
    fs::create_dir_all(&temp_dir).expect("create temp dir");
    let script_path = write_server_script(
        &temp_dir,
        "alpha-mcp.sh",
        &discovery_only_stdio_server_script("alpha"),
    );
    let server = stdio_server_config("alpha", &script_path, &temp_dir);
    let mut storage = open_storage(&temp_dir.join("test-ok.db"));
    let mut managed_registry =
        ManagedMcpRegistry::load(&mut storage, std::slice::from_ref(&server))
            .expect("load managed registry");
    let mut tool_registry = ToolRegistry::with_builtins();
    let mut client = admin_client();
    let mut pending_events = Vec::new();
    let payload = serde_json::to_vec(&serde_json::json!({ "server_id": "alpha" }))
        .expect("serialize test request");

    let response = handle_test_managed_mcp_server(
        McpCommandContext {
            client: &mut client,
            request_id: "req-test-ok",
            tool_registry: &mut tool_registry,
            storage: &mut storage,
            pending_events: &mut pending_events,
            client_id: 41,
            mcp_runtime_manager: None,
            managed_mcp_registry: &mut managed_registry,
        },
        &payload,
    );

    let response_text = String::from_utf8(response).expect("utf8 response");
    assert!(response_text.starts_with("+OK TEST_MANAGED_MCP_SERVER "));
    assert!(response_text.contains("\"reachable\":true"));
    assert!(response_text.contains("\"tool_count\":1"));
    let tested = managed_registry.server("alpha").expect("tested record");
    assert_eq!(tested.discovery_status.as_str(), "cached");
    assert!(tested
        .last_test_result
        .as_ref()
        .is_some_and(ManagedMcpTestResult::reachable));
    let reopened =
        ManagedMcpRegistry::load(&mut storage, &[server]).expect("reload managed registry");
    let reopened_last_test = reopened
        .server("alpha")
        .and_then(|record| record.last_test_result.as_ref())
        .expect("reloaded last test result");
    assert_eq!(reopened_last_test.discovered_tools.len(), 1);
    assert!(reopened_last_test.prompts.is_empty());
    assert!(reopened_last_test.resources.is_empty());
    assert!(matches!(
        pending_events.as_slice(),
        [KernelEvent::LobbyChanged { reason }] if reason == "managed_mcp_server_tested"
    ));

    let _ = fs::remove_dir_all(temp_dir);
}

#[test]
fn test_managed_mcp_server_isolates_transport_failures_as_unreachable_results() {
    let temp_dir = unique_temp_dir("bernos-mcp-cmd-test-fail");
    fs::create_dir_all(&temp_dir).expect("create temp dir");
    let broken_script = write_server_script(&temp_dir, "broken-mcp.sh", "#!/bin/sh\nexit 1\n");
    let server = stdio_server_config("broken", &broken_script, &temp_dir);
    let mut storage = open_storage(&temp_dir.join("test-fail.db"));
    let mut managed_registry =
        ManagedMcpRegistry::load(&mut storage, &[server]).expect("load managed registry");
    let mut tool_registry = ToolRegistry::with_builtins();
    let mut client = admin_client();
    let mut pending_events = Vec::new();
    let payload = serde_json::to_vec(&serde_json::json!({ "server_id": "broken" }))
        .expect("serialize test request");

    let response = handle_test_managed_mcp_server(
        McpCommandContext {
            client: &mut client,
            request_id: "req-test-fail",
            tool_registry: &mut tool_registry,
            storage: &mut storage,
            pending_events: &mut pending_events,
            client_id: 43,
            mcp_runtime_manager: None,
            managed_mcp_registry: &mut managed_registry,
        },
        &payload,
    );

    let response_text = String::from_utf8(response).expect("utf8 response");
    assert!(response_text.starts_with("+OK TEST_MANAGED_MCP_SERVER "));
    assert!(response_text.contains("\"reachable\":false"));
    let tested = managed_registry.server("broken").expect("tested record");
    assert_eq!(tested.discovery_status.as_str(), "failed");
    assert!(tested
        .last_test_result
        .as_ref()
        .is_some_and(|result| !result.reachable()));

    let _ = fs::remove_dir_all(temp_dir);
}

#[test]
fn list_mcp_catalog_providers_returns_builtin_descriptors() {
    let temp_dir = unique_temp_dir("bernos-mcp-cmd-list-providers");
    fs::create_dir_all(&temp_dir).expect("create temp dir");
    let mut storage = open_storage(&temp_dir.join("list-providers.db"));
    let mut managed_registry = ManagedMcpRegistry::load(&mut storage, &[]).expect("load registry");
    let mut tool_registry = ToolRegistry::with_builtins();
    let mut client = admin_client();
    let mut pending_events = Vec::new();

    let response = handle_list_mcp_catalog_providers(
        McpCommandContext {
            client: &mut client,
            request_id: "req-list-providers",
            tool_registry: &mut tool_registry,
            storage: &mut storage,
            pending_events: &mut pending_events,
            client_id: 47,
            mcp_runtime_manager: None,
            managed_mcp_registry: &mut managed_registry,
        },
        b"",
    );

    let response_text = String::from_utf8(response).expect("utf8 response");
    assert!(response_text.starts_with("+OK LIST_MCP_CATALOG_PROVIDERS "));
    assert!(response_text.contains("\"official_registry_openapi\""));

    let _ = fs::remove_dir_all(temp_dir);
}

#[test]
fn search_mcp_catalog_returns_normalized_package_views() {
    let temp_dir = unique_temp_dir("bernos-mcp-cmd-search");
    fs::create_dir_all(&temp_dir).expect("create temp dir");
    let mut storage = open_storage(&temp_dir.join("search.db"));
    let mut managed_registry = ManagedMcpRegistry::load(&mut storage, &[]).expect("load registry");
    let mut tool_registry = ToolRegistry::with_builtins();
    let mut client = admin_client();
    let mut pending_events = Vec::new();
    let payload = serde_json::to_vec(&McpCatalogSearchRequest {
        provider_id: "official_registry_openapi".to_string(),
        search: Some("github".to_string()),
        cursor: None,
        limit: Some(5),
        version: Some("latest".to_string()),
    })
    .expect("serialize search request");

    let response = super::catalog::handle_search_mcp_catalog_with(
        McpCommandContext {
            client: &mut client,
            request_id: "req-search",
            tool_registry: &mut tool_registry,
            storage: &mut storage,
            pending_events: &mut pending_events,
            client_id: 49,
            mcp_runtime_manager: None,
            managed_mcp_registry: &mut managed_registry,
        },
        &payload,
        |_storage, provider_id, query| {
            assert_eq!(provider_id, "official_registry_openapi");
            assert_eq!(query.search.as_deref(), Some("github"));
            Ok(McpCatalogSearchResponse {
                packages: vec![sample_catalog_package()],
                next_cursor: Some("cursor-2".to_string()),
                count: 1,
            })
        },
    );

    let response_text = String::from_utf8(response).expect("utf8 response");
    assert!(response_text.starts_with("+OK SEARCH_MCP_CATALOG "));
    assert!(response_text.contains("\"package_id\":\"@acme/github-mcp\""));
    assert!(response_text.contains(
        "\"recommended_capability_categories\":[\"repository_hosting\",\"issue_tracker\"]"
    ));

    let _ = fs::remove_dir_all(temp_dir);
}

#[test]
fn import_mcp_catalog_server_persists_record_and_emits_lobby_change() {
    let temp_dir = unique_temp_dir("bernos-mcp-cmd-import");
    fs::create_dir_all(&temp_dir).expect("create temp dir");
    let mut storage = open_storage(&temp_dir.join("import.db"));
    let mut managed_registry = ManagedMcpRegistry::load(&mut storage, &[]).expect("load registry");
    let mut tool_registry = ToolRegistry::with_builtins();
    let mut client = admin_client();
    let mut pending_events = Vec::new();
    let payload = serde_json::to_vec(&ManagedMcpCatalogImportRequest {
        provider_id: "official_registry_openapi".to_string(),
        package_id: "@acme/github-mcp".to_string(),
        server_id: "acme-github".to_string(),
        version: Some("latest".to_string()),
        display_name: Some("Acme GitHub".to_string()),
        description: Some("Imported server".to_string()),
        tool_prefix: Some("acme_github".to_string()),
        exposed_tools: vec!["repo.read".to_string()],
        default_allowlisted: true,
        default_global_state: "installed_disabled".to_string(),
        trust_policy: "untrusted".to_string(),
        approval_policy: "direct".to_string(),
        roots_policy: "enabled".to_string(),
        capability_categories: vec!["repository_hosting".to_string()],
        transport_env: std::collections::BTreeMap::from([(
            "GITHUB_TOKEN".to_string(),
            "${GITHUB_TOKEN}".to_string(),
        )]),
    })
    .expect("serialize import request");

    let response = super::catalog::handle_import_mcp_catalog_server_with(
        McpCommandContext {
            client: &mut client,
            request_id: "req-import",
            tool_registry: &mut tool_registry,
            storage: &mut storage,
            pending_events: &mut pending_events,
            client_id: 53,
            mcp_runtime_manager: None,
            managed_mcp_registry: &mut managed_registry,
        },
        &payload,
        |_storage, provider_id, package_id, version| {
            assert_eq!(provider_id, "official_registry_openapi");
            assert_eq!(package_id, "@acme/github-mcp");
            assert_eq!(version, Some("latest"));
            Ok(sample_catalog_package())
        },
    );

    let response_text = String::from_utf8(response).expect("utf8 response");
    assert!(response_text.starts_with("+OK IMPORT_MCP_CATALOG_SERVER "));
    let created = managed_registry
        .server("acme-github")
        .expect("imported managed record");
    assert_eq!(created.source_kind.as_str(), "registry_import");
    assert_eq!(created.discovery_status.as_str(), "cached");
    assert_eq!(created.capability_bindings.len(), 1);
    assert!(matches!(
        pending_events.as_slice(),
        [KernelEvent::LobbyChanged { reason }] if reason == "managed_mcp_server_imported"
    ));

    let _ = fs::remove_dir_all(temp_dir);
}

#[test]
fn create_managed_mcp_server_persists_manual_record() {
    let temp_dir = unique_temp_dir("bernos-mcp-cmd-create");
    fs::create_dir_all(&temp_dir).expect("create temp dir");
    let script_path = write_server_script(
        &temp_dir,
        "manual-mcp.sh",
        &discovery_only_stdio_server_script("manual"),
    );
    let mut storage = open_storage(&temp_dir.join("create.db"));
    let mut managed_registry = ManagedMcpRegistry::load(&mut storage, &[]).expect("load registry");
    let mut tool_registry = ToolRegistry::with_builtins();
    let mut client = admin_client();
    let mut pending_events = Vec::new();
    let payload = serde_json::to_vec(&ManagedMcpManualServerCreateRequest {
        server_id: "manual-server".to_string(),
        display_name: "Manual Server".to_string(),
        description: Some("Created manually".to_string()),
        transport: ManagedMcpTransportConfigView::Stdio {
            command: script_path.to_string_lossy().to_string(),
            args: vec!["--stdio".to_string()],
            cwd: Some(temp_dir.to_string_lossy().to_string()),
            env: std::collections::BTreeMap::new(),
            timeout_ms: 8_000,
        },
        trust_policy: "trusted".to_string(),
        approval_policy: "approval_required".to_string(),
        roots_policy: "enabled".to_string(),
        default_global_state: "globally_enabled".to_string(),
        tool_prefix: Some("manual".to_string()),
        exposed_tools: vec!["echo".to_string()],
        default_allowlisted: false,
        capability_categories: vec!["filesystem".to_string()],
    })
    .expect("serialize create request");

    let response = handle_create_managed_mcp_server(
        McpCommandContext {
            client: &mut client,
            request_id: "req-create",
            tool_registry: &mut tool_registry,
            storage: &mut storage,
            pending_events: &mut pending_events,
            client_id: 59,
            mcp_runtime_manager: None,
            managed_mcp_registry: &mut managed_registry,
        },
        &payload,
    );

    let response_text = String::from_utf8(response).expect("utf8 response");
    assert!(response_text.starts_with("+OK CREATE_MANAGED_MCP_SERVER "));
    let created = managed_registry
        .server("manual-server")
        .expect("manual managed record");
    assert_eq!(created.source_kind.as_str(), "manual");
    assert_eq!(created.default_global_state.as_str(), "globally_enabled");
    assert_eq!(
        created.capability_bindings[0].category,
        "filesystem_extension"
    );
    assert!(matches!(
        pending_events.as_slice(),
        [KernelEvent::LobbyChanged { reason }] if reason == "managed_mcp_server_created"
    ));

    let _ = fs::remove_dir_all(temp_dir);
}

fn kernel_config_with_mcp_enabled() -> KernelConfig {
    let mut config = KernelConfig::default();
    config.mcp.enabled = true;
    config
}

fn admin_client() -> crate::transport::Client {
    let mut client = test_client();
    client.authenticated = true;
    client.negotiated_protocol_version = Some("v1".to_string());
    client
        .enabled_capabilities
        .insert("mcp_admin_v1".to_string());
    client
}

fn sample_catalog_package() -> McpCatalogServerPackage {
    McpCatalogServerPackage {
        provider_id: "official_registry_openapi".to_string(),
        package_id: "@acme/github-mcp".to_string(),
        canonical_source_url: "https://registry.example.test/acme/github-mcp".to_string(),
        display_name: "Acme GitHub".to_string(),
        description: Some("Repo and issue access".to_string()),
        transport_kind: "stdio".to_string(),
        install_template: Some(McpCatalogInstallTemplate {
            transport: McpCatalogTransportTemplate {
                kind: "stdio".to_string(),
                command: Some("npx".to_string()),
                args: vec!["@acme/github-mcp".to_string()],
                cwd: None,
                env: std::collections::BTreeMap::new(),
            },
            readme_url: Some("https://example.test/readme".to_string()),
        }),
        env_requirements: vec![McpCatalogRequirementField {
            key: "GITHUB_TOKEN".to_string(),
            description: Some("GitHub PAT".to_string()),
            required: true,
        }],
        auth_requirements: Vec::new(),
        declared_tools: vec![McpCatalogToolSummary {
            name: "repo_read".to_string(),
            title: Some("Repo Read".to_string()),
            description: Some("Read repositories".to_string()),
        }],
        declared_resources: vec!["repos".to_string()],
        declared_prompts: vec!["summarize".to_string()],
        recommended_capability_categories: vec![
            "repository_hosting".to_string(),
            "issue_tracker".to_string(),
        ],
    }
}
