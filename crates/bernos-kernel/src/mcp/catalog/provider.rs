#![allow(dead_code)]

use super::community::CommunityMarketplaceProvider;
use super::models::{
    McpCatalogProviderDescriptor, McpCatalogSearchQuery, McpCatalogSearchResponse,
    McpCatalogServerPackage,
};
use super::official_registry::OfficialRegistryProvider;
use thiserror::Error;

pub(crate) trait McpCatalogProvider {
    fn descriptor(&self) -> McpCatalogProviderDescriptor;
    fn search(
        &self,
        query: &McpCatalogSearchQuery,
    ) -> Result<McpCatalogSearchResponse, McpCatalogProviderError>;
    fn fetch_package(
        &self,
        package_id: &str,
        version: Option<&str>,
    ) -> Result<McpCatalogServerPackage, McpCatalogProviderError>;
}

pub(crate) fn builtin_provider_descriptors() -> Vec<McpCatalogProviderDescriptor> {
    let providers: [&dyn McpCatalogProvider; 2] =
        [&OfficialRegistryProvider, &CommunityMarketplaceProvider];
    providers
        .iter()
        .map(|provider| provider.descriptor())
        .collect()
}

#[derive(Debug, Error)]
pub(crate) enum McpCatalogProviderError {
    #[error("catalog provider '{provider_id}' does not support this operation yet")]
    Unsupported { provider_id: String },

    #[error("catalog provider HTTP failure: {0}")]
    Http(String),

    #[error("catalog provider returned an invalid response: {0}")]
    InvalidResponse(String),
}

#[cfg(test)]
mod tests {
    use super::{builtin_provider_descriptors, McpCatalogProvider, McpCatalogSearchQuery};
    use crate::mcp::catalog::official_registry::OfficialRegistryProvider;

    #[test]
    fn builtin_providers_expose_stable_normalized_descriptors() {
        let descriptors = builtin_provider_descriptors();

        assert_eq!(descriptors.len(), 2);
        assert_eq!(descriptors[0].provider_id, "official_registry_openapi");
        assert!(descriptors[0].official);
        assert_eq!(descriptors[1].provider_id, "community_marketplace_adapter");
        assert!(!descriptors[1].official);
    }

    #[test]
    fn official_provider_rejects_zero_limit_queries_before_network() {
        let provider = OfficialRegistryProvider;
        let error = provider
            .search(&McpCatalogSearchQuery {
                limit: 0,
                ..Default::default()
            })
            .unwrap_err();

        assert!(matches!(
            error,
            super::McpCatalogProviderError::InvalidResponse(_)
        ));
    }
}
