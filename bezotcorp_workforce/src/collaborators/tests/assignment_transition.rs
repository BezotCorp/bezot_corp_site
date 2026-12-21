use std::fs;
use std::path::PathBuf;

use serde_json::json;

use bezotcorp_site_common::new_uuid;

use crate::collaborators::{
    Assignment, Attention, DirectoryLock, EmploymentState,
    Experience, Registry, RoleProfile, ToolAdministration, ToolState,
};

fn setup() -> (PathBuf, Registry, PathBuf) {
    let root = std::env::temp_dir().join(format!(
        "bezotcorp-assignment-{}",
        new_uuid(),
    ));

    let registry = Registry::open(&root).unwrap();
    registry.register("worker").unwrap();

    let directory = registry.directory("worker").unwrap();
    fs::create_dir_all(&directory).unwrap();

    Assignment::new(
        "BezotCorp".to_string(),
        "General".to_string(),
        RoleProfile::General,
    )
    .unwrap()
    .initialize(&directory)
    .unwrap();

    ToolState::initialize(&directory).unwrap();
    EmploymentState::initialize(&directory).unwrap();

    (root, registry, directory)
}

fn prepare_requests(directory: &std::path::Path) {
    let mut state =
        ToolState::load(directory, RoleProfile::General).unwrap();

    state.grant(
        directory,
        RoleProfile::General,
        "search_web",
    ).unwrap();

    state.request(
        directory,
        RoleProfile::General,
        "create_draft",
        "Editorial work",
    ).unwrap();
}

fn write_journal(directory: &std::path::Path, id: &str) {
    let previous = Assignment::new(
        "BezotCorp".to_string(),
        "General".to_string(),
        RoleProfile::General,
    ).unwrap();

    let next = Assignment::new(
        "BezotCorp".to_string(),
        "Editor".to_string(),
        RoleProfile::Editorial,
    ).unwrap();

    let journal = json!({
        "operation_id": id,
        "date": "2026-12-21",
        "previous": previous,
        "next": next,
    });

    fs::write(
        directory.join("assignment-transition.json"),
        serde_json::to_vec_pretty(&journal).unwrap(),
    ).unwrap();
}

#[test]
fn reassignment_reconciles_requests_without_creating_individual_grants() {
    let (root, registry, directory) = setup();

    prepare_requests(&directory);

    registry.change_assignment(
        "worker",
        "BezotCorp",
        "Editor",
        RoleProfile::Editorial,
    ).unwrap();

    let state =
        ToolState::load(&directory, RoleProfile::Editorial).unwrap();

    let context = state.context(RoleProfile::Editorial).unwrap();

    assert_eq!(context["requests"][0]["status"], "granted");
    assert_eq!(context["individual_grants"], json!(["search_web"]));

    registry.change_assignment(
        "worker",
        "BezotCorp",
        "General",
        RoleProfile::General,
    ).unwrap();

    let state =
        ToolState::load(&directory, RoleProfile::General).unwrap();

    let permissions =
        state.effective_permissions(RoleProfile::General).unwrap();

    assert!(permissions.iter().any(|name| name == "search_web"));
    assert!(!permissions.iter().any(|name| name == "create_draft"));

    assert_eq!(Experience::context(&directory).unwrap()["count"], 2);
    assert!(!directory.join("assignment-transition.json").exists());

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn interrupted_assignment_is_recovered_before_tool_administration() {
    let (root, registry, directory) = setup();

    prepare_requests(&directory);
    let id = new_uuid();
    write_journal(&directory, &id);

    let administration = ToolAdministration::new(&registry);
    let result = administration.describe("worker").unwrap();

    assert_eq!(result["role"], "Editor");
    assert_eq!(
        result["permissions"]["requests"][0]["status"],
        "granted",
    );

    assert_eq!(
        Experience::context(&directory).unwrap()["count"],
        1,
    );

    assert!(Attention::has_pending(&directory).unwrap());
    assert!(!directory.join("assignment-transition.json").exists());

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn replay_after_assignment_installation_does_not_duplicate_experience() {
    let (root, registry, directory) = setup();

    prepare_requests(&directory);

    let id = new_uuid();
    write_journal(&directory, &id);

    let journal = fs::read(
        directory.join("assignment-transition.json"),
    ).unwrap();

    let administration = ToolAdministration::new(&registry);
    administration.describe("worker").unwrap();

    let checkpoint = Attention::checkpoint(&directory).unwrap();

    // Reproduce the durable state immediately before journal removal.
    fs::write(
        directory.join("assignment-transition.json"),
        journal,
    ).unwrap();

    administration.describe("worker").unwrap();

    assert_eq!(Experience::context(&directory).unwrap()["count"], 1);
    assert_eq!(Attention::checkpoint(&directory).unwrap(), checkpoint);
    assert!(!directory.join("assignment-transition.json").exists());

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn reassignment_cannot_overlap_tool_administration() {
    let (root, registry, directory) = setup();

    let lock = DirectoryLock::tool_administration(&directory).unwrap();

    let error = registry.change_assignment(
        "worker",
        "BezotCorp",
        "Editor",
        RoleProfile::Editorial,
    ).unwrap_err();

    assert_eq!(error.kind(), std::io::ErrorKind::WouldBlock);
    assert!(!directory.join("assignment-transition.json").exists());

    let assignment = Assignment::load(&directory).unwrap();
    assert_eq!(assignment.role(), "General");

    drop(lock);

    registry.change_assignment(
        "worker",
        "BezotCorp",
        "Editor",
        RoleProfile::Editorial,
    ).unwrap();

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn conflicting_assignment_journal_is_preserved() {
    let (root, registry, directory) = setup();

    write_journal(&directory, &new_uuid());

    Assignment::new(
        "BezotCorp".to_string(),
        "Other".to_string(),
        RoleProfile::General,
    ).unwrap().replace(&directory).unwrap();

    let journal = fs::read(
        directory.join("assignment-transition.json"),
    ).unwrap();

    let administration = ToolAdministration::new(&registry);
    assert!(administration.describe("worker").is_err());

    assert_eq!(
        Assignment::load(&directory).unwrap().role(),
        "Other",
    );

    assert_eq!(
        fs::read(directory.join("assignment-transition.json")).unwrap(),
        journal,
    );

    assert_eq!(Experience::context(&directory).unwrap()["count"], 0);

    fs::remove_dir_all(root).unwrap();
}
