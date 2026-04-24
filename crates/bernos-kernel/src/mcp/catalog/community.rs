use super::models::{
    McpCatalogProviderDescriptor, McpCatalogSearchQuery, McpCatalogSearchResponse,
    McpCatalogServerPackage,
};
use super::provider::{McpCatalogProvider, McpCatalogProviderError};

pub(crate) struct CommunityMarketplaceProvider;

impl McpCatalogProvider for CommunityMarketplaceProvider {
    fn descriptor(&self) -> McpCatalogProviderDescriptor {
        McpCatalogProviderDescriptor {
            provider_id: "community_marketplace_adapter".to_string(),
            label: "Community MCP Marketplace".to_string(),
            description:
                "Community-facing MCP discovery adapter kept separate from runtime execution."
                    .to_string(),
            official: false,
        }
    }

    fn search(
        &self,
        _query: &McpCatalogSearchQuery,
    ) -> Result<McpCatalogSearchResponse, McpCatalogProviderError> {
        Err(McpCatalogProviderError::Unsupported {
            provider_id: self.descriptor().provider_id,
        })
    }

    fn fetch_package(
        &self,
        _package_id: &str,
        _version: Option<&str>,
    ) -> Result<McpCatalogServerPackage, McpCatalogProviderError> {
        Err(McpCatalogProviderError::Unsupported {
            provider_id: self.descriptor().provider_id,
        })
    }
}
