use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use std::path::Path;

use crate::models::kernel::WorkspaceSnapshot;

use super::db::{open_connection, table_exists};

#[derive(Debug, Deserialize)]
struct StoredSessionCapabilitySelection {
    #[serde(default)]
    categories: Vec<String>,
}

pub fn hydrate_workspace_snapshot_capabilities(
    workspace_root: &Path,
    snapshot: &mut WorkspaceSnapshot,
) -> Result<(), String> {
    let Some(connection) = open_connection(workspace_root)? else {
        return Ok(());
    };

    snapshot.active_capability_categories =
        load_session_active_capability_categories(&connection, &snapshot.session_id)?;
    Ok(())
}

fn load_session_active_capability_categories(
    connection: &Connection,
    session_id: &str,
) -> Result<Option<Vec<String>>, String> {
    if !table_exists(connection, "session_capability_selections")? {
        return Ok(None);
    }

    let raw = connection
        .query_row(
            r#"
            SELECT selection_json
            FROM session_capability_selections
            WHERE session_id = ?1
            "#,
            params![session_id],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(|err| err.to_string())?;

    raw.map(|json| {
        serde_json::from_str::<StoredSessionCapabilitySelection>(&json)
            .map(|selection| selection.categories)
            .map_err(|err| err.to_string())
    })
    .transpose()
}
