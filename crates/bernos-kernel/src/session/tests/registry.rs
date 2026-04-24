use super::{SessionRegistry, SessionState};
use crate::session::{SessionBoundarySelection, SessionCapabilitySelection};
use crate::storage::StorageService;
use crate::tools::boundary::BoundaryMode;
use crate::tools::invocation::{
    FilesystemBoundaryPolicy, PathGrantAccessMode, ProcessPathGrant, WebBoundaryPolicy,
};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

#[test]
fn sessions_survive_reopen_without_reusing_stale_active_pid() {
    let dir = make_temp_dir("bernos_session_registry");
    let db_path = dir.join("bernos.db");

    let mut storage = StorageService::open(&db_path).expect("open storage");
    let first_boot = storage
        .record_kernel_boot("0.5.0-test")
        .expect("record first boot");
    let mut registry =
        SessionRegistry::load(&mut storage, first_boot.boot_id).expect("load registry");
    let boundary_selection = SessionBoundarySelection {
        filesystem_boundary: FilesystemBoundaryPolicy {
            mode: BoundaryMode::DenyAll,
            write_enabled_by_default: false,
            denied_subtrees: vec!["workspace/private".to_string()],
            ..FilesystemBoundaryPolicy::default()
        },
        web_boundary: WebBoundaryPolicy {
            denied_hosts: vec!["example.com".to_string()],
            ..WebBoundaryPolicy::default()
        },
        path_grants: vec![ProcessPathGrant {
            root: "workspace/docs".to_string(),
            access_mode: PathGrantAccessMode::ReadOnly,
            capsule: Some("docs".to_string()),
            label: Some("Docs".to_string()),
        }],
    };
    let session_id = registry
        .open_session(
            &mut storage,
            "Persist me across reboot",
            "rt-test",
            Some(SessionCapabilitySelection {
                categories: vec!["repository_hosting".to_string()],
                ..SessionCapabilitySelection::default()
            }),
            Some(boundary_selection.clone()),
        )
        .expect("open session");
    registry
        .bind_pid(&mut storage, &session_id, "rt-test", 11)
        .expect("bind pid");

    drop(registry);
    drop(storage);

    let mut reopened_storage = StorageService::open(&db_path).expect("reopen storage");
    let second_boot = reopened_storage
        .record_kernel_boot("0.5.0-test")
        .expect("record second boot");
    let reopened_registry =
        SessionRegistry::load(&mut reopened_storage, second_boot.boot_id).expect("load registry");

    let reopened_session = reopened_registry
        .session(&session_id)
        .expect("session should survive reboot");
    assert_eq!(reopened_session.active_pid, None);
    assert_eq!(reopened_session.state, SessionState::Idle);
    assert_eq!(
        reopened_session
            .capability_selection
            .as_ref()
            .map(|selection| selection.categories.as_slice()),
        Some(vec!["repository_hosting".to_string()].as_slice())
    );
    assert_eq!(
        reopened_session.boundary_selection.as_ref(),
        Some(&boundary_selection)
    );
    assert_eq!(reopened_registry.session_id_for_pid(11), None);

    let _ = fs::remove_dir_all(dir);
}

fn make_temp_dir(prefix: &str) -> PathBuf {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("{prefix}_{}_{}", std::process::id(), timestamp));
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}
