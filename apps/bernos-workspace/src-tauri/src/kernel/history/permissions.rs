use std::path::Path;

use bernos_control_models::{
    FilesystemBoundaryPolicyView, PathGrantAccessMode, PathGrantView, ProcessPermissionsView,
    WebBoundaryPolicyView,
};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;

use crate::models::kernel::WorkspaceSnapshot;

use super::db::{open_connection, table_exists};

#[derive(Debug, Deserialize, Default)]
struct StoredSessionBoundarySelection {
    #[serde(default)]
    filesystem_boundary: FilesystemBoundaryPolicyView,
    #[serde(default)]
    web_boundary: WebBoundaryPolicyView,
    #[serde(default)]
    path_grants: Vec<StoredPathGrant>,
}

#[derive(Debug, Deserialize)]
struct StoredPathGrant {
    root: String,
    #[serde(default = "default_path_grant_access_mode")]
    access_mode: PathGrantAccessMode,
    #[serde(default)]
    capsule: Option<String>,
    #[serde(default)]
    label: Option<String>,
}

pub fn hydrate_workspace_snapshot_permissions(
    workspace_root: &Path,
    snapshot: &mut WorkspaceSnapshot,
) -> Result<(), String> {
    if snapshot.permissions.is_some() {
        return Ok(());
    }

    let Some(connection) = open_connection(workspace_root)? else {
        return Ok(());
    };

    snapshot.permissions = load_session_permissions(&connection, &snapshot.session_id)?;
    Ok(())
}

fn load_session_permissions(
    connection: &Connection,
    session_id: &str,
) -> Result<Option<ProcessPermissionsView>, String> {
    if !table_exists(connection, "session_boundary_selections")? {
        return Ok(None);
    }

    let raw = connection
        .query_row(
            r#"
            SELECT selection_json
            FROM session_boundary_selections
            WHERE session_id = ?1
            "#,
            params![session_id],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(|err| err.to_string())?;

    raw.map(|json| {
        serde_json::from_str::<StoredSessionBoundarySelection>(&json)
            .map(build_permissions_view)
            .map_err(|err| err.to_string())
    })
    .transpose()
}

fn build_permissions_view(selection: StoredSessionBoundarySelection) -> ProcessPermissionsView {
    let path_grants = selection
        .path_grants
        .into_iter()
        .map(|grant| PathGrantView {
            workspace_relative: !std::path::Path::new(&grant.root).is_absolute(),
            root: grant.root,
            access_mode: grant.access_mode,
            capsule: grant.capsule,
            label: grant.label,
        })
        .collect::<Vec<_>>();
    let path_scopes = path_grants
        .iter()
        .map(|grant| grant.root.clone())
        .collect::<Vec<_>>();

    ProcessPermissionsView {
        trust_scope: "interactive_chat".to_string(),
        actions_allowed: false,
        allowed_tools: Vec::new(),
        path_grants,
        path_scopes,
        filesystem_boundary: selection.filesystem_boundary,
        web_boundary: selection.web_boundary,
    }
}

fn default_path_grant_access_mode() -> PathGrantAccessMode {
    PathGrantAccessMode::AutonomousWrite
}
