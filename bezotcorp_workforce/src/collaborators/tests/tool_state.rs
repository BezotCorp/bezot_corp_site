use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::collaborators::ToolState;

fn temporary_directory(name: &str) -> std::path::PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock must be after the Unix epoch")
        .as_nanos();

    let directory = std::env::temp_dir().join(format!(
        "bezotcorp-workforce-{name}-{}-{unique}",
        std::process::id(),
    ));

    fs::create_dir_all(&directory).expect("temporary collaborator directory must be created");

    directory
}

#[test]
fn loading_missing_tool_state_does_not_create_it() {
    let directory = temporary_directory("missing-tool-state");

    assert!(ToolState::load(&directory).is_err());
    assert!(!directory.join("tool-state.json").exists());

    fs::remove_dir_all(&directory).expect("temporary collaborator directory must be removed");
}

#[test]
fn initialization_creates_the_requested_tool_state() {
    let directory = temporary_directory("initialized-tool-state");

    ToolState::initialize(&directory, &["list_notes".to_string()])
        .expect("tool state must initialize");

    let state = ToolState::load(&directory).expect("initialized tool state must load");

    assert_eq!(state.granted(), ["list_notes"]);

    fs::remove_dir_all(&directory).expect("temporary collaborator directory must be removed");
}
