use std::fs;
use std::sync::Barrier;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::collaborators::Experience;

#[test]
fn concurrent_experience_updates_are_preserved() {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock must be after the Unix epoch")
        .as_nanos();
    let directory = std::env::temp_dir().join(format!(
        "bezotcorp-workforce-experience-{}-{unique}",
        std::process::id(),
    ));
    fs::create_dir_all(&directory).expect("directory must be created");

    let barrier = Barrier::new(8);
    std::thread::scope(|scope| {
        for worker in 0..8 {
            let directory = &directory;
            let barrier = &barrier;
            scope.spawn(move || {
                barrier.wait();
                for index in 0..16 {
                    Experience::HrRequestSubmitted {
                        date: "2026-12-21".to_string(),
                        request_id: format!("{worker}-{index}"),
                        subject: "Interview".to_string(),
                    }
                    .record(directory)
                    .expect("experience must be recorded");
                }
            });
        }
    });

    let context = Experience::context(&directory).expect("experience must load");
    assert_eq!(context["count"], 128);
    let stored = fs::read(directory.join("experiences.json"))
        .expect("experience file must exist");
    let entries: Vec<serde_json::Value> =
        serde_json::from_slice(&stored).expect("experience file must be valid");
    let identifiers: std::collections::BTreeSet<_> = entries.iter()
        .map(|entry| entry["request_id"].as_str().expect("identifier must exist"))
        .collect();
    for worker in 0..8 {
        for index in 0..16 {
            assert!(identifiers.contains(format!("{worker}-{index}").as_str()));
        }
    }
    fs::remove_dir_all(&directory).expect("directory must be removed");
}
