use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub(crate) struct McpCatalogCacheEntry {
    pub(crate) provider_id: String,
    pub(crate) cache_key: String,
    pub(crate) document_kind: String,
    pub(crate) payload: Value,
    pub(crate) fetched_at_ms: i64,
    #[serde(default)]
    pub(crate) expires_at_ms: Option<i64>,
}
