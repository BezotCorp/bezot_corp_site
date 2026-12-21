use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::collaborators::HumanResources;

fn temporary_directory(name: &str) -> std::path::PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock must be after the Unix epoch")
        .as_nanos();

    let directory = std::env::temp_dir().join(format!(
        "bezotcorp-workforce-hr-{name}-{}-{unique}",
        std::process::id(),
    ));

    fs::create_dir_all(&directory)
        .expect("temporary directory must be created");

    directory
}

#[test]
fn collaborator_can_request_and_cancel_hr_interview() {
    let directory = temporary_directory("request");

    let human_resources = HumanResources::open(&directory)
        .expect("human resources must open");

    let request = human_resources
        .request(
            "Career discussion",
            "I would like to discuss my future role.",
        )
        .expect("HR request must be created");

    let id = request["id"]
        .as_str()
        .expect("HR request must have an identifier")
        .to_string();

    assert_eq!(request["status"], "pending");

    let cancelled = human_resources
        .resolve(
            &id,
            "cancelled",
            "The discussion is no longer necessary.",
        )
        .expect("HR request must be cancelled");

    assert_eq!(cancelled["status"], "cancelled");

    fs::remove_dir_all(&directory)
        .expect("temporary directory must be removed");
}

#[test]
fn human_resources_can_answer_request() {
    let directory = temporary_directory("response");

    let human_resources = HumanResources::open(&directory)
        .expect("human resources must open");

    let request = human_resources
        .request(
            "Promotion",
            "I would like to discuss additional responsibilities.",
        )
        .expect("HR request must be created");

    let id = request["id"]
        .as_str()
        .expect("HR request must have an identifier");

    let resolved = human_resources
        .resolve(
            id,
            "accepted",
            "An interview is approved.",
        )
        .expect("HR request must be resolved");

    assert_eq!(resolved["status"], "accepted");

    fs::remove_dir_all(&directory)
        .expect("temporary directory must be removed");
}

#[test]
fn resolved_hr_requests_do_not_exhaust_storage() {
    let directory = temporary_directory("capacity");
    let human_resources = HumanResources::open(&directory)
        .expect("human resources must open");
    let pending = human_resources.request("Pending interview", "Keep this request")
        .expect("pending request must be created");
    let pending_id = pending["id"].as_str().expect("request must have an identifier");
    let mut resolved_ids = Vec::new();

    for index in 0..256 {
        let request = human_resources.request("Interview", &format!("Request {index}"))
            .expect("new request must be accepted");
        let id = request["id"].as_str().expect("request must have an identifier");
        human_resources.resolve(id, "accepted", "Interview approved")
            .expect("request must be resolved");
        resolved_ids.push(id.to_string());
    }

    let reopened = HumanResources::open(&directory)
        .expect("human resources must reopen");
    assert_eq!(reopened.list(0).expect("requests must list")["count"], 256);
    assert_eq!(reopened.read(pending_id).expect("pending request must survive")["status"], "pending");
    assert_eq!(
        reopened.read(&resolved_ids[0]).expect_err("oldest resolved request must be removed").kind(),
        std::io::ErrorKind::NotFound,
    );
    assert_eq!(reopened.read(&resolved_ids[255]).expect("latest request must survive")["status"], "accepted");

    fs::remove_dir_all(&directory).expect("temporary directory must be removed");
}
