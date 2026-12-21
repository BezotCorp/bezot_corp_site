use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::collaborators::EmploymentState;

fn temporary_directory(name: &str) -> std::path::PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock must be after the Unix epoch")
        .as_nanos();

    let directory = std::env::temp_dir().join(format!(
        "bezotcorp-workforce-employment-{name}-{}-{unique}",
        std::process::id(),
    ));

    fs::create_dir_all(&directory)
        .expect("temporary directory must be created");

    directory
}

#[test]
fn employment_starts_working() {
    let directory = temporary_directory("working");

    EmploymentState::initialize(&directory)
        .expect("employment state must initialize");

    let state = EmploymentState::load(&directory)
        .expect("employment state must load");

    assert!(state.is_working());
    assert_eq!(state.status(), "working");

    fs::remove_dir_all(&directory)
        .expect("temporary directory must be removed");
}

#[test]
fn collaborator_can_refuse_and_resume_work() {
    let directory = temporary_directory("refusal");

    EmploymentState::initialize(&directory)
        .expect("employment state must initialize");

    let mut state = EmploymentState::load(&directory)
        .expect("employment state must load");

    state
        .set(
            &directory,
            "work_refusal",
            "I want to discuss my working conditions",
        )
        .expect("work refusal must be persisted");

    assert!(!state.is_working());

    state
        .set(
            &directory,
            "working",
            "I am ready to resume work",
        )
        .expect("work resumption must be persisted");

    assert!(state.is_working());

    fs::remove_dir_all(&directory)
        .expect("temporary directory must be removed");
}
