use crate::storage::{StorageError, StorageService};
use rusqlite::params;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StoredSessionBoundarySelection {
    pub(crate) session_id: String,
    pub(crate) selection_json: String,
    pub(crate) created_at_ms: i64,
    pub(crate) updated_at_ms: i64,
}

impl StorageService {
    pub(crate) fn load_session_boundary_selections(
        &self,
    ) -> Result<Vec<StoredSessionBoundarySelection>, StorageError> {
        let mut statement = self.connection.prepare(
            r#"
            SELECT session_id, selection_json, created_at_ms, updated_at_ms
            FROM session_boundary_selections
            ORDER BY created_at_ms ASC, session_id ASC
            "#,
        )?;
        let rows = statement.query_map([], |row| {
            Ok(StoredSessionBoundarySelection {
                session_id: row.get(0)?,
                selection_json: row.get(1)?,
                created_at_ms: row.get(2)?,
                updated_at_ms: row.get(3)?,
            })
        })?;

        let mut selections = Vec::new();
        for row in rows {
            selections.push(row?);
        }

        Ok(selections)
    }

    pub(crate) fn upsert_session_boundary_selection(
        &mut self,
        record: &StoredSessionBoundarySelection,
    ) -> Result<(), StorageError> {
        self.connection.execute(
            r#"
            INSERT INTO session_boundary_selections (
                session_id,
                selection_json,
                created_at_ms,
                updated_at_ms
            ) VALUES (?1, ?2, ?3, ?4)
            ON CONFLICT(session_id) DO UPDATE SET
                selection_json = excluded.selection_json,
                updated_at_ms = excluded.updated_at_ms
            "#,
            params![
                record.session_id,
                record.selection_json,
                record.created_at_ms,
                record.updated_at_ms
            ],
        )?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::storage::StorageService;

    use super::StoredSessionBoundarySelection;

    #[test]
    fn session_boundary_selections_round_trip_through_storage() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system time")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("bernos-session-boundaries-{unique}"));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let db_path = dir.join("bernos.db");
        let mut storage = StorageService::open(&db_path).expect("open storage");
        storage
            .insert_session("sess-1", "Session 1", "idle", None, None, 1, 1)
            .expect("insert parent session");

        let record = StoredSessionBoundarySelection {
            session_id: "sess-1".to_string(),
            selection_json: r#"{"filesystem_boundary":{"mode":"deny_all"},"web_boundary":{"denied_hosts":["example.com"]},"path_grants":[{"root":"workspace/docs","access_mode":"read_only"}]}"#.to_string(),
            created_at_ms: 10,
            updated_at_ms: 20,
        };

        storage
            .upsert_session_boundary_selection(&record)
            .expect("persist session boundary selection");
        let loaded = storage
            .load_session_boundary_selections()
            .expect("load session boundary selections");

        assert_eq!(loaded, vec![record]);

        let _ = std::fs::remove_dir_all(dir);
    }
}
