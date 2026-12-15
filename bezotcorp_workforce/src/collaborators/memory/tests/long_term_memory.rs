use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::json;

use crate::collaborators::LongTermMemory;

fn temporary_directory(name: &str) -> std::path::PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock must be after the Unix epoch")
        .as_nanos();

    let directory = std::env::temp_dir().join(format!(
        "bezotcorp-workforce-memory-{name}-{}-{unique}",
        std::process::id(),
    ));

    fs::create_dir_all(&directory)
        .expect("temporary memory directory must be created");

    directory
}

#[test]
fn missing_long_term_memory_loads_empty() {
    let directory = temporary_directory("missing");

    let memory =
        LongTermMemory::load(&directory).expect("missing memory must load");

    let context = memory
        .context(&json!({"subject": "anything"}))
        .expect("memory context must be available");

    assert_eq!(context["pending_observations"], 0);
    assert_eq!(
        context["memories"]
            .as_array()
            .expect("memories must be an array")
            .len(),
        0,
    );

    fs::remove_dir_all(&directory)
        .expect("temporary memory directory must be removed");
}

#[test]
fn observation_is_stored_in_the_single_memory_state() {
    let directory = temporary_directory("observation");

    let mut memory =
        LongTermMemory::load(&directory).expect("memory must load");

    memory
        .observe(
            &json!({
                "action": "search_web",
                "success": true,
                "result": {
                    "query": "example"
                }
            }),
            &directory,
        )
        .expect("observation must be persisted");

    let storage = directory.join("long-term-memory.json");

    assert!(storage.is_file());
    assert!(!directory.join("memory-observations.json").exists());

    let value: serde_json::Value = serde_json::from_slice(
        &fs::read(&storage).expect("memory state must be readable"),
    )
    .expect("memory state must be valid JSON");

    assert_eq!(
        value["entries"]
            .as_array()
            .expect("entries must be an array")
            .len(),
        0,
    );

    assert_eq!(
        value["observations"]
            .as_array()
            .expect("observations must be an array")
            .len(),
        1,
    );

    let reloaded =
        LongTermMemory::load(&directory).expect("memory state must reload");

    let context = reloaded
        .context(&json!({"subject": "example"}))
        .expect("memory context must be available");

    assert_eq!(context["pending_observations"], 1);

    fs::remove_dir_all(&directory)
        .expect("temporary memory directory must be removed");
}

#[test]
fn malformed_memory_state_is_rejected() {
    let directory = temporary_directory("malformed");

    fs::write(
        directory.join("long-term-memory.json"),
        r#"{
  "entries": [],
  "observations": [],
  "unexpected": true
}"#,
    )
    .expect("invalid memory state must be written");

    assert!(LongTermMemory::load(&directory).is_err());

    fs::remove_dir_all(&directory)
        .expect("temporary memory directory must be removed");
}
