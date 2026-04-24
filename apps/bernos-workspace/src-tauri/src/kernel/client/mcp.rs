use bernos_control_models::{
    ManagedMcpServerMutationResult, ManagedMcpServerRemovalResult, ManagedMcpServerTestResult,
    McpCatalogProviderListResult, McpCatalogSearchResult, McpRuntimeReloadResult,
};
use bernos_protocol::OpCode;

use super::transport::{self, KernelBridge, KernelBridgeResult};

impl KernelBridge {
    pub fn list_mcp_catalog_providers(
        &mut self,
    ) -> KernelBridgeResult<McpCatalogProviderListResult> {
        let response = self.send_control_command(OpCode::ListMcpCatalogProviders, &[])?;
        if response.kind != "+OK" {
            self.drop_connection();
            return Err(transport::decode_protocol_error(
                &response.code,
                &response.payload,
            ));
        }

        self.decode_response(
            &response.payload,
            &[bernos_protocol::schema::LIST_MCP_CATALOG_PROVIDERS],
        )
    }

    pub fn search_mcp_catalog(
        &mut self,
        payload: &str,
    ) -> KernelBridgeResult<McpCatalogSearchResult> {
        let response = self.send_control_command(OpCode::SearchMcpCatalog, payload.as_bytes())?;
        if response.kind != "+OK" {
            self.drop_connection();
            return Err(transport::decode_protocol_error(
                &response.code,
                &response.payload,
            ));
        }

        self.decode_response(
            &response.payload,
            &[bernos_protocol::schema::SEARCH_MCP_CATALOG],
        )
    }

    pub fn import_mcp_catalog_server(
        &mut self,
        payload: &str,
    ) -> KernelBridgeResult<ManagedMcpServerMutationResult> {
        let response =
            self.send_control_command(OpCode::ImportMcpCatalogServer, payload.as_bytes())?;
        if response.kind != "+OK" {
            self.drop_connection();
            return Err(transport::decode_protocol_error(
                &response.code,
                &response.payload,
            ));
        }

        self.decode_response(
            &response.payload,
            &[bernos_protocol::schema::IMPORT_MCP_CATALOG_SERVER],
        )
    }

    pub fn create_managed_mcp_server(
        &mut self,
        payload: &str,
    ) -> KernelBridgeResult<ManagedMcpServerMutationResult> {
        let response =
            self.send_control_command(OpCode::CreateManagedMcpServer, payload.as_bytes())?;
        if response.kind != "+OK" {
            self.drop_connection();
            return Err(transport::decode_protocol_error(
                &response.code,
                &response.payload,
            ));
        }

        self.decode_response(
            &response.payload,
            &[bernos_protocol::schema::CREATE_MANAGED_MCP_SERVER],
        )
    }

    pub fn patch_managed_mcp_server(
        &mut self,
        payload: &str,
    ) -> KernelBridgeResult<ManagedMcpServerMutationResult> {
        let response =
            self.send_control_command(OpCode::PatchManagedMcpServer, payload.as_bytes())?;
        if response.kind != "+OK" {
            self.drop_connection();
            return Err(transport::decode_protocol_error(
                &response.code,
                &response.payload,
            ));
        }

        self.decode_response(
            &response.payload,
            &[bernos_protocol::schema::PATCH_MANAGED_MCP_SERVER],
        )
    }

    pub fn remove_managed_mcp_server(
        &mut self,
        server_id: &str,
    ) -> KernelBridgeResult<ManagedMcpServerRemovalResult> {
        let payload = serde_json::to_vec(&serde_json::json!({ "server_id": server_id }))?;
        let response = self.send_control_command(OpCode::RemoveManagedMcpServer, &payload)?;
        if response.kind != "+OK" {
            self.drop_connection();
            return Err(transport::decode_protocol_error(
                &response.code,
                &response.payload,
            ));
        }

        self.decode_response(
            &response.payload,
            &[bernos_protocol::schema::REMOVE_MANAGED_MCP_SERVER],
        )
    }

    pub fn test_managed_mcp_server(
        &mut self,
        server_id: &str,
    ) -> KernelBridgeResult<ManagedMcpServerTestResult> {
        let payload = serde_json::to_vec(&serde_json::json!({ "server_id": server_id }))?;
        let response = self.send_control_command(OpCode::TestManagedMcpServer, &payload)?;
        if response.kind != "+OK" {
            self.drop_connection();
            return Err(transport::decode_protocol_error(
                &response.code,
                &response.payload,
            ));
        }

        self.decode_response(
            &response.payload,
            &[bernos_protocol::schema::TEST_MANAGED_MCP_SERVER],
        )
    }

    pub fn reload_mcp_runtime(&mut self) -> KernelBridgeResult<McpRuntimeReloadResult> {
        let response = self.send_control_command(OpCode::ReloadMcpRuntime, &[])?;
        if response.kind != "+OK" {
            self.drop_connection();
            return Err(transport::decode_protocol_error(
                &response.code,
                &response.payload,
            ));
        }

        self.decode_response(
            &response.payload,
            &[bernos_protocol::schema::RELOAD_MCP_RUNTIME],
        )
    }
}
