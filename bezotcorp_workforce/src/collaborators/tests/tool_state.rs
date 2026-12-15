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

fn write_tool_state(directory: &std::path::Path, content: &str) {
    fs::write(directory.join("tool-state.json"), content)
        .expect("tool state fixture must be written");
}

#[test]
fn loading_tool_state_rejects_unknown_request_status() {
    let directory = temporary_directory("invalid-tool-request-status");

    write_tool_state(
        &directory,
        r#"{
  "granted": [],
  "requests": [
    {
      "name": "list_notes",
      "reason": "Need to inspect notes",
      "status": "unknown",
      "requested_at": "2026-12-15",
      "resolved_at": null
    }
  ]
}"#,
    );

    assert!(ToolState::load(&directory).is_err());

    fs::remove_dir_all(&directory)
        .expect("temporary collaborator directory must be removed");
}

#[test]
fn loading_tool_state_rejects_invalid_request_resolution() {
    let directory = temporary_directory("invalid-tool-request-resolution");

    write_tool_state(
        &directory,
        r#"{
  "granted": [],
  "requests": [
    {
      "name": "list_notes",
      "reason": "Need to inspect notes",
      "status": "granted",
      "requested_at": "2026-12-15",
      "resolved_at": null
    }
  ]
}"#,
    );

    assert!(ToolState::load(&directory).is_err());

    fs::remove_dir_all(&directory)
        .expect("temporary collaborator directory must be removed");
}

#[test]
fn loading_tool_state_rejects_invalid_request_date() {
    let directory = temporary_directory("invalid-tool-request-date");

    write_tool_state(
        &directory,
        r#"{
  "granted": [],
  "requests": [
    {
      "name": "list_notes",
      "reason": "Need to inspect notes",
      "status": "pending",
      "requested_at": "2026-02-30",
      "resolved_at": null
    }
  ]
}"#,
    );

    assert!(ToolState::load(&directory).is_err());

    fs::remove_dir_all(&directory)
        .expect("temporary collaborator directory must be removed");
}

#[test]
fn loading_tool_state_rejects_unknown_requested_tool() {
    let directory = temporary_directory("unknown-requested-tool");

    write_tool_state(
        &directory,
        r#"{
  "granted": [],
  "requests": [
    {
      "name": "tool_that_does_not_exist",
      "reason": "Need an unavailable capability",
      "status": "pending",
      "requested_at": "2026-12-15",
      "resolved_at": null
    }
  ]
}"#,
    );

    assert!(ToolState::load(&directory).is_err());

    fs::remove_dir_all(&directory)
        .expect("temporary collaborator directory must be removed");
}

#[test]
fn loading_tool_state_rejects_pending_request_for_granted_tool() {
    let directory = temporary_directory("pending-granted-tool");

    write_tool_state(
        &directory,
        r#"{
  "granted": [
    "list_notes"
  ],
  "requests": [
    {
      "name": "list_notes",
      "reason": "Need to inspect notes",
      "status": "pending",
      "requested_at": "2026-12-15",
      "resolved_at": null
    }
  ]
}"#,
    );

    assert!(ToolState::load(&directory).is_err());

    fs::remove_dir_all(&directory)
        .expect("temporary collaborator directory must be removed");
}

#[test]
fn loading_tool_state_rejects_duplicate_pending_requests() {
    let directory = temporary_directory("duplicate-pending-request");

    write_tool_state(
        &directory,
        r#"{
  "granted": [],
  "requests": [
    {
      "name": "list_notes",
      "reason": "First request",
      "status": "pending",
      "requested_at": "2026-12-15",
      "resolved_at": null
    },
    {
      "name": "list_notes",
      "reason": "Second request",
      "status": "pending",
      "requested_at": "2026-12-15",
      "resolved_at": null
    }
  ]
}"#,
    );

    assert!(ToolState::load(&directory).is_err());

    fs::remove_dir_all(&directory)
        .expect("temporary collaborator directory must be removed");
}

#[test]
fn loading_tool_state_rejects_unknown_request_fields() {
    let directory = temporary_directory("unknown-tool-request-field");

    write_tool_state(
        &directory,
        r#"{
  "granted": [],
  "requests": [
    {
      "name": "list_notes",
      "reason": "Need to inspect notes",
      "status": "pending",
      "requested_at": "2026-12-15",
      "resolved_at": null,
      "unexpected": true
    }
  ]
}"#,
    );

    assert!(ToolState::load(&directory).is_err());

    fs::remove_dir_all(&directory)
        .expect("temporary collaborator directory must be removed");
}
