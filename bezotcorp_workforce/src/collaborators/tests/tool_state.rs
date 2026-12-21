use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::collaborators::{RoleProfile, ToolState};

fn temporary_directory(name: &str) -> std::path::PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock must be after the Unix epoch")
        .as_nanos();

    let directory = std::env::temp_dir().join(format!(
        "bezotcorp-workforce-tools-{name}-{}-{unique}",
        std::process::id(),
    ));

    fs::create_dir_all(&directory)
        .expect("temporary directory must be created");

    directory
}

#[test]
fn initialization_stores_no_role_permissions() {
    let directory = temporary_directory("initial");

    ToolState::initialize(&directory)
        .expect("tool state must initialize");

    let state = ToolState::load(
        &directory,
        RoleProfile::General,
    )
    .expect("tool state must load");

    let context = state
        .context(RoleProfile::General)
        .expect("tool context must be available");

    assert_eq!(
        context["individual_grants"]
            .as_array()
            .expect("individual grants must be an array")
            .len(),
        0,
    );

    assert!(
        context["effective"]
            .as_array()
            .expect("effective permissions must be an array")
            .iter()
            .any(|value| value == "list_notes")
    );

    fs::remove_dir_all(&directory)
        .expect("temporary directory must be removed");
}

#[test]
fn individual_permission_survives_role_change() {
    let directory = temporary_directory("role-change");

    ToolState::initialize(&directory)
        .expect("tool state must initialize");

    let mut state = ToolState::load(
        &directory,
        RoleProfile::General,
    )
    .expect("tool state must load");

    state
        .grant(
            &directory,
            RoleProfile::General,
            "search_web",
        )
        .expect("individual permission must be granted");

    let state = ToolState::load(
        &directory,
        RoleProfile::Editorial,
    )
    .expect("tool state must load under another role");

    let permissions = state
        .effective_permissions(RoleProfile::Editorial)
        .expect("effective permissions must be available");

    assert!(
        permissions.iter().any(|name| name == "search_web")
    );

    assert!(
        permissions
            .iter()
            .any(|name| name == "create_draft")
    );

    fs::remove_dir_all(&directory)
        .expect("temporary directory must be removed");
}

#[test]
fn required_role_permission_cannot_be_revoked() {
    let directory = temporary_directory("required");

    ToolState::initialize(&directory)
        .expect("tool state must initialize");

    let mut state = ToolState::load(
        &directory,
        RoleProfile::General,
    )
    .expect("tool state must load");

    assert!(
        state
            .revoke(
                &directory,
                RoleProfile::General,
                "list_notes",
            )
            .is_err()
    );

    fs::remove_dir_all(&directory)
        .expect("temporary directory must be removed");
}

#[test]
fn loading_missing_tool_state_does_not_create_it() {
    let directory = temporary_directory("missing");

    assert!(
        ToolState::load(
            &directory,
            RoleProfile::General,
        )
        .is_err()
    );

    assert!(
        !directory.join("tool-state.json").exists()
    );

    fs::remove_dir_all(&directory)
        .expect("temporary directory must be removed");
}
