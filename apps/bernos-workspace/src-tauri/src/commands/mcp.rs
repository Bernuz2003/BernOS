use bernos_control_models::{
    ManagedMcpServerMutationResult, ManagedMcpServerRemovalResult, ManagedMcpServerTestResult,
    McpCatalogProviderListResult, McpCatalogSearchResult, McpRuntimeReloadResult,
};
use tauri::State;

use super::run_blocking;
use crate::state::AppState;

#[tauri::command]
pub async fn list_mcp_catalog_providers(
    state: State<'_, AppState>,
) -> Result<McpCatalogProviderListResult, String> {
    let bridge = state.bridge.clone();
    run_blocking(move || {
        let mut bridge = bridge
            .lock()
            .map_err(|_| "Bridge state lock poisoned".to_string())?;
        bridge
            .list_mcp_catalog_providers()
            .map_err(|err| err.to_string())
    })
    .await
}

#[tauri::command]
pub async fn search_mcp_catalog(
    payload: String,
    state: State<'_, AppState>,
) -> Result<McpCatalogSearchResult, String> {
    let bridge = state.bridge.clone();
    run_blocking(move || {
        let mut bridge = bridge
            .lock()
            .map_err(|_| "Bridge state lock poisoned".to_string())?;
        bridge
            .search_mcp_catalog(&payload)
            .map_err(|err| err.to_string())
    })
    .await
}

#[tauri::command]
pub async fn import_mcp_catalog_server(
    payload: String,
    state: State<'_, AppState>,
) -> Result<ManagedMcpServerMutationResult, String> {
    let bridge = state.bridge.clone();
    run_blocking(move || {
        let mut bridge = bridge
            .lock()
            .map_err(|_| "Bridge state lock poisoned".to_string())?;
        bridge
            .import_mcp_catalog_server(&payload)
            .map_err(|err| err.to_string())
    })
    .await
}

#[tauri::command]
pub async fn create_managed_mcp_server(
    payload: String,
    state: State<'_, AppState>,
) -> Result<ManagedMcpServerMutationResult, String> {
    let bridge = state.bridge.clone();
    run_blocking(move || {
        let mut bridge = bridge
            .lock()
            .map_err(|_| "Bridge state lock poisoned".to_string())?;
        bridge
            .create_managed_mcp_server(&payload)
            .map_err(|err| err.to_string())
    })
    .await
}

#[tauri::command]
pub async fn update_managed_mcp_server(
    payload: String,
    state: State<'_, AppState>,
) -> Result<ManagedMcpServerMutationResult, String> {
    let bridge = state.bridge.clone();
    run_blocking(move || {
        let mut bridge = bridge
            .lock()
            .map_err(|_| "Bridge state lock poisoned".to_string())?;
        bridge
            .patch_managed_mcp_server(&payload)
            .map_err(|err| err.to_string())
    })
    .await
}

#[tauri::command]
pub async fn remove_managed_mcp_server(
    server_id: String,
    state: State<'_, AppState>,
) -> Result<ManagedMcpServerRemovalResult, String> {
    let bridge = state.bridge.clone();
    run_blocking(move || {
        let mut bridge = bridge
            .lock()
            .map_err(|_| "Bridge state lock poisoned".to_string())?;
        bridge
            .remove_managed_mcp_server(&server_id)
            .map_err(|err| err.to_string())
    })
    .await
}

#[tauri::command]
pub async fn test_managed_mcp_server(
    server_id: String,
    state: State<'_, AppState>,
) -> Result<ManagedMcpServerTestResult, String> {
    let bridge = state.bridge.clone();
    run_blocking(move || {
        let mut bridge = bridge
            .lock()
            .map_err(|_| "Bridge state lock poisoned".to_string())?;
        bridge
            .test_managed_mcp_server(&server_id)
            .map_err(|err| err.to_string())
    })
    .await
}

#[tauri::command]
pub async fn reload_mcp_runtime(
    state: State<'_, AppState>,
) -> Result<McpRuntimeReloadResult, String> {
    let bridge = state.bridge.clone();
    run_blocking(move || {
        let mut bridge = bridge
            .lock()
            .map_err(|_| "Bridge state lock poisoned".to_string())?;
        bridge.reload_mcp_runtime().map_err(|err| err.to_string())
    })
    .await
}
