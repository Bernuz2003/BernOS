use crate::storage::{StorageError, StorageService};
use rusqlite::params;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StoredManagedMcpServerRecord {
    pub(crate) server_id: String,
    pub(crate) source_kind: String,
    pub(crate) provider_id: Option<String>,
    pub(crate) package_ref: Option<String>,
    pub(crate) display_name: String,
    pub(crate) default_global_state: String,
    pub(crate) discovery_status: String,
    pub(crate) record_json: String,
    pub(crate) created_at_ms: i64,
    pub(crate) updated_at_ms: i64,
}

impl StorageService {
    pub(crate) fn load_managed_mcp_servers(
        &self,
    ) -> Result<Vec<StoredManagedMcpServerRecord>, StorageError> {
        let mut statement = self.connection.prepare(
            r#"
            SELECT
                server_id,
                source_kind,
                provider_id,
                package_ref,
                display_name,
                default_global_state,
                discovery_status,
                record_json,
                created_at_ms,
                updated_at_ms
            FROM managed_mcp_servers
            ORDER BY created_at_ms ASC, server_id ASC
            "#,
        )?;
        let rows = statement.query_map([], |row| {
            Ok(StoredManagedMcpServerRecord {
                server_id: row.get(0)?,
                source_kind: row.get(1)?,
                provider_id: row.get(2)?,
                package_ref: row.get(3)?,
                display_name: row.get(4)?,
                default_global_state: row.get(5)?,
                discovery_status: row.get(6)?,
                record_json: row.get(7)?,
                created_at_ms: row.get(8)?,
                updated_at_ms: row.get(9)?,
            })
        })?;

        let mut servers = Vec::new();
        for row in rows {
            servers.push(row?);
        }

        Ok(servers)
    }

    pub(crate) fn upsert_managed_mcp_server(
        &mut self,
        record: &StoredManagedMcpServerRecord,
    ) -> Result<(), StorageError> {
        self.connection.execute(
            r#"
            INSERT INTO managed_mcp_servers (
                server_id,
                source_kind,
                provider_id,
                package_ref,
                display_name,
                default_global_state,
                discovery_status,
                record_json,
                created_at_ms,
                updated_at_ms
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
            ON CONFLICT(server_id) DO UPDATE SET
                source_kind = excluded.source_kind,
                provider_id = excluded.provider_id,
                package_ref = excluded.package_ref,
                display_name = excluded.display_name,
                default_global_state = excluded.default_global_state,
                discovery_status = excluded.discovery_status,
                record_json = excluded.record_json,
                updated_at_ms = excluded.updated_at_ms
            "#,
            params![
                record.server_id,
                record.source_kind,
                record.provider_id,
                record.package_ref,
                record.display_name,
                record.default_global_state,
                record.discovery_status,
                record.record_json,
                record.created_at_ms,
                record.updated_at_ms
            ],
        )?;

        Ok(())
    }
}
