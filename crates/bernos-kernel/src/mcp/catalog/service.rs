use thiserror::Error;

use super::community::CommunityMarketplaceProvider;
use super::models::{McpCatalogSearchQuery, McpCatalogSearchResponse, McpCatalogServerPackage};
use super::official_registry::OfficialRegistryProvider;
use super::provider::{builtin_provider_descriptors, McpCatalogProvider, McpCatalogProviderError};
use crate::storage::{
    current_timestamp_ms, StorageError, StorageService, StoredMcpCatalogCacheEntry,
};

#[derive(Debug, Error)]
pub(crate) enum McpCatalogServiceError {
    #[error("catalog provider '{provider_id}' was not found")]
    ProviderNotFound { provider_id: String },

    #[error("{0}")]
    Provider(#[from] McpCatalogProviderError),

    #[error("{0}")]
    Storage(#[from] StorageError),

    #[error("failed to encode catalog package cache entry for provider '{provider_id}' package '{package_id}': {source}")]
    EncodeCache {
        provider_id: String,
        package_id: String,
        #[source]
        source: serde_json::Error,
    },
}

pub(crate) fn provider_descriptors() -> Vec<super::models::McpCatalogProviderDescriptor> {
    builtin_provider_descriptors()
}

pub(crate) fn search_builtin_catalog(
    storage: &mut StorageService,
    provider_id: &str,
    query: &McpCatalogSearchQuery,
) -> Result<McpCatalogSearchResponse, McpCatalogServiceError> {
    with_builtin_provider(provider_id, |provider| {
        search_catalog_with_provider(storage, provider, query)
    })
}

pub(crate) fn fetch_builtin_package(
    storage: &mut StorageService,
    provider_id: &str,
    package_id: &str,
    version: Option<&str>,
) -> Result<McpCatalogServerPackage, McpCatalogServiceError> {
    with_builtin_provider(provider_id, |provider| {
        fetch_package_with_provider(storage, provider, package_id, version)
    })
}

pub(crate) fn search_catalog_with_provider(
    storage: &mut StorageService,
    provider: &dyn McpCatalogProvider,
    query: &McpCatalogSearchQuery,
) -> Result<McpCatalogSearchResponse, McpCatalogServiceError> {
    let response = provider.search(query)?;
    let version = query.version.as_deref().unwrap_or("latest");
    for package in &response.packages {
        cache_package(storage, package, Some(version))?;
    }
    Ok(response)
}

pub(crate) fn fetch_package_with_provider(
    storage: &mut StorageService,
    provider: &dyn McpCatalogProvider,
    package_id: &str,
    version: Option<&str>,
) -> Result<McpCatalogServerPackage, McpCatalogServiceError> {
    let package = provider.fetch_package(package_id, version)?;
    cache_package(storage, &package, version)?;
    Ok(package)
}

fn with_builtin_provider<T>(
    provider_id: &str,
    f: impl FnOnce(&dyn McpCatalogProvider) -> Result<T, McpCatalogServiceError>,
) -> Result<T, McpCatalogServiceError> {
    let provider_id = provider_id.trim();
    if provider_id.is_empty() {
        return Err(McpCatalogServiceError::ProviderNotFound {
            provider_id: provider_id.to_string(),
        });
    }

    let providers: [&dyn McpCatalogProvider; 2] =
        [&OfficialRegistryProvider, &CommunityMarketplaceProvider];
    let provider = providers
        .into_iter()
        .find(|candidate| candidate.descriptor().provider_id == provider_id)
        .ok_or_else(|| McpCatalogServiceError::ProviderNotFound {
            provider_id: provider_id.to_string(),
        })?;

    f(provider)
}

fn cache_package(
    storage: &mut StorageService,
    package: &McpCatalogServerPackage,
    version: Option<&str>,
) -> Result<(), McpCatalogServiceError> {
    let payload_json =
        serde_json::to_string(package).map_err(|source| McpCatalogServiceError::EncodeCache {
            provider_id: package.provider_id.clone(),
            package_id: package.package_id.clone(),
            source,
        })?;
    let now_ms = current_timestamp_ms();
    storage.upsert_mcp_catalog_cache_entry(&StoredMcpCatalogCacheEntry {
        provider_id: package.provider_id.clone(),
        cache_key: format!(
            "package:{}:{}",
            version.unwrap_or("latest"),
            package.package_id
        ),
        document_kind: "package".to_string(),
        payload_json,
        fetched_at_ms: now_ms,
        expires_at_ms: Some(now_ms + 3_600_000),
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use crate::mcp::catalog::models::{
        McpCatalogInstallTemplate, McpCatalogProviderDescriptor, McpCatalogRequirementField,
        McpCatalogSearchQuery, McpCatalogSearchResponse, McpCatalogServerPackage,
        McpCatalogToolSummary, McpCatalogTransportTemplate,
    };
    use crate::mcp::catalog::provider::{McpCatalogProvider, McpCatalogProviderError};
    use crate::mcp::test_support::{open_storage, unique_temp_dir};

    use super::{fetch_package_with_provider, provider_descriptors, search_catalog_with_provider};

    struct StubProvider;

    impl McpCatalogProvider for StubProvider {
        fn descriptor(&self) -> McpCatalogProviderDescriptor {
            McpCatalogProviderDescriptor {
                provider_id: "stub".to_string(),
                label: "Stub".to_string(),
                description: "Stub provider".to_string(),
                official: false,
            }
        }

        fn search(
            &self,
            _query: &McpCatalogSearchQuery,
        ) -> Result<McpCatalogSearchResponse, McpCatalogProviderError> {
            Ok(McpCatalogSearchResponse {
                packages: vec![sample_package()],
                next_cursor: Some("cursor-2".to_string()),
                count: 1,
            })
        }

        fn fetch_package(
            &self,
            _package_id: &str,
            _version: Option<&str>,
        ) -> Result<McpCatalogServerPackage, McpCatalogProviderError> {
            Ok(sample_package())
        }
    }

    #[test]
    fn provider_descriptors_include_official_registry() {
        let descriptors = provider_descriptors();
        assert!(descriptors
            .iter()
            .any(|descriptor| descriptor.provider_id == "official_registry_openapi"));
    }

    #[test]
    fn search_catalog_caches_returned_packages() {
        let temp_dir = unique_temp_dir("bernos-catalog-search");
        std::fs::create_dir_all(&temp_dir).expect("create temp dir");
        let mut storage = open_storage(&temp_dir.join("catalog-search.db"));

        let response = search_catalog_with_provider(
            &mut storage,
            &StubProvider,
            &McpCatalogSearchQuery::default(),
        )
        .expect("search catalog");

        assert_eq!(response.count, 1);
        let entries = storage
            .load_mcp_catalog_cache_entries()
            .expect("load cache entries");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].provider_id, "stub");

        let _ = std::fs::remove_dir_all(temp_dir);
    }

    #[test]
    fn fetch_package_caches_exact_package_document() {
        let temp_dir = unique_temp_dir("bernos-catalog-fetch");
        std::fs::create_dir_all(&temp_dir).expect("create temp dir");
        let mut storage = open_storage(&temp_dir.join("catalog-fetch.db"));

        let package = fetch_package_with_provider(
            &mut storage,
            &StubProvider,
            "@acme/github-mcp",
            Some("1.2.3"),
        )
        .expect("fetch package");

        assert_eq!(package.package_id, "@acme/github-mcp");
        let entries = storage
            .load_mcp_catalog_cache_entries()
            .expect("load cache entries");
        assert_eq!(entries[0].cache_key, "package:1.2.3:@acme/github-mcp");

        let _ = std::fs::remove_dir_all(temp_dir);
    }

    fn sample_package() -> McpCatalogServerPackage {
        McpCatalogServerPackage {
            provider_id: "stub".to_string(),
            package_id: "@acme/github-mcp".to_string(),
            canonical_source_url: "https://example.test/github".to_string(),
            display_name: "Acme GitHub".to_string(),
            description: Some("Repo access".to_string()),
            transport_kind: "stdio".to_string(),
            install_template: Some(McpCatalogInstallTemplate {
                transport: McpCatalogTransportTemplate {
                    kind: "stdio".to_string(),
                    command: Some("npx".to_string()),
                    args: vec!["@acme/github-mcp".to_string()],
                    cwd: None,
                    env: BTreeMap::new(),
                },
                readme_url: Some("https://example.test/readme".to_string()),
            }),
            env_requirements: vec![McpCatalogRequirementField {
                key: "GITHUB_TOKEN".to_string(),
                description: Some("Token".to_string()),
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
            recommended_capability_categories: vec!["repository_hosting".to_string()],
        }
    }
}
