use crate::storage::{StorageError, StorageService};
use rusqlite::params;

#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StoredMcpCatalogCacheEntry {
    pub(crate) provider_id: String,
    pub(crate) cache_key: String,
    pub(crate) document_kind: String,
    pub(crate) payload_json: String,
    pub(crate) fetched_at_ms: i64,
    pub(crate) expires_at_ms: Option<i64>,
}

impl StorageService {
    #[allow(dead_code)]
    pub(crate) fn load_mcp_catalog_cache_entries(
        &self,
    ) -> Result<Vec<StoredMcpCatalogCacheEntry>, StorageError> {
        let mut statement = self.connection.prepare(
            r#"
            SELECT provider_id, cache_key, document_kind, payload_json, fetched_at_ms, expires_at_ms
            FROM mcp_catalog_cache
            ORDER BY provider_id ASC, cache_key ASC
            "#,
        )?;
        let rows = statement.query_map([], |row| {
            Ok(StoredMcpCatalogCacheEntry {
                provider_id: row.get(0)?,
                cache_key: row.get(1)?,
                document_kind: row.get(2)?,
                payload_json: row.get(3)?,
                fetched_at_ms: row.get(4)?,
                expires_at_ms: row.get(5)?,
            })
        })?;

        let mut entries = Vec::new();
        for row in rows {
            entries.push(row?);
        }

        Ok(entries)
    }

    #[allow(dead_code)]
    pub(crate) fn upsert_mcp_catalog_cache_entry(
        &mut self,
        entry: &StoredMcpCatalogCacheEntry,
    ) -> Result<(), StorageError> {
        self.connection.execute(
            r#"
            INSERT INTO mcp_catalog_cache (
                provider_id,
                cache_key,
                document_kind,
                payload_json,
                fetched_at_ms,
                expires_at_ms
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
            ON CONFLICT(provider_id, cache_key) DO UPDATE SET
                document_kind = excluded.document_kind,
                payload_json = excluded.payload_json,
                fetched_at_ms = excluded.fetched_at_ms,
                expires_at_ms = excluded.expires_at_ms
            "#,
            params![
                entry.provider_id,
                entry.cache_key,
                entry.document_kind,
                entry.payload_json,
                entry.fetched_at_ms,
                entry.expires_at_ms
            ],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::storage::StorageService;

    use super::StoredMcpCatalogCacheEntry;

    #[test]
    fn catalog_cache_entries_round_trip_through_storage() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system time")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("bernos-mcp-cache-{unique}"));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let db_path = dir.join("bernos.db");
        let mut storage = StorageService::open(&db_path).expect("open storage");

        let entry = StoredMcpCatalogCacheEntry {
            provider_id: "official_registry_openapi".to_string(),
            cache_key: "package:@acme/github-mcp".to_string(),
            document_kind: "package".to_string(),
            payload_json: "{\"package_id\":\"@acme/github-mcp\"}".to_string(),
            fetched_at_ms: 10,
            expires_at_ms: Some(20),
        };

        storage
            .upsert_mcp_catalog_cache_entry(&entry)
            .expect("persist cache entry");
        let loaded = storage
            .load_mcp_catalog_cache_entries()
            .expect("load cache entries");

        assert_eq!(loaded, vec![entry]);

        let _ = std::fs::remove_dir_all(dir);
    }
}
