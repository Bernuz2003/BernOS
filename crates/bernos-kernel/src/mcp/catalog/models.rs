use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

fn default_search_limit() -> usize {
    30
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct McpCatalogProviderDescriptor {
    pub(crate) provider_id: String,
    pub(crate) label: String,
    pub(crate) description: String,
    pub(crate) official: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct McpCatalogRequirementField {
    pub(crate) key: String,
    #[serde(default)]
    pub(crate) description: Option<String>,
    #[serde(default = "default_required")]
    pub(crate) required: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct McpCatalogTransportTemplate {
    pub(crate) kind: String,
    #[serde(default)]
    pub(crate) command: Option<String>,
    #[serde(default)]
    pub(crate) args: Vec<String>,
    #[serde(default)]
    pub(crate) cwd: Option<String>,
    #[serde(default)]
    pub(crate) env: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct McpCatalogInstallTemplate {
    pub(crate) transport: McpCatalogTransportTemplate,
    #[serde(default)]
    pub(crate) readme_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct McpCatalogToolSummary {
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) title: Option<String>,
    #[serde(default)]
    pub(crate) description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct McpCatalogServerPackage {
    pub(crate) provider_id: String,
    pub(crate) package_id: String,
    pub(crate) canonical_source_url: String,
    pub(crate) display_name: String,
    #[serde(default)]
    pub(crate) description: Option<String>,
    pub(crate) transport_kind: String,
    #[serde(default)]
    pub(crate) install_template: Option<McpCatalogInstallTemplate>,
    #[serde(default)]
    pub(crate) env_requirements: Vec<McpCatalogRequirementField>,
    #[serde(default)]
    pub(crate) auth_requirements: Vec<McpCatalogRequirementField>,
    #[serde(default)]
    pub(crate) declared_tools: Vec<McpCatalogToolSummary>,
    #[serde(default)]
    pub(crate) declared_resources: Vec<String>,
    #[serde(default)]
    pub(crate) declared_prompts: Vec<String>,
    #[serde(default)]
    pub(crate) recommended_capability_categories: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct McpCatalogSearchQuery {
    #[serde(default)]
    pub(crate) search: Option<String>,
    #[serde(default)]
    pub(crate) cursor: Option<String>,
    #[serde(default = "default_search_limit")]
    pub(crate) limit: usize,
    #[serde(default)]
    pub(crate) version: Option<String>,
}

impl Default for McpCatalogSearchQuery {
    fn default() -> Self {
        Self {
            search: None,
            cursor: None,
            limit: default_search_limit(),
            version: Some("latest".to_string()),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct McpCatalogSearchResponse {
    #[serde(default)]
    pub(crate) packages: Vec<McpCatalogServerPackage>,
    #[serde(default)]
    pub(crate) next_cursor: Option<String>,
    pub(crate) count: usize,
}

fn default_required() -> bool {
    true
}
