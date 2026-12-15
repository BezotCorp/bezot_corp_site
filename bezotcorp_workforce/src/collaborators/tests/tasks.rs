use std::{env, fs, io};

use serde_json::json;

use bezotcorp_site_common::new_uuid;

use crate::collaborators::Registry;

#[test]
fn only_assignee_can_complete_accepted_work() -> io::Result<()> {
    let root = env::temp_dir().join(format!("workforce-tasks-{}", new_uuid()));

    let result = (|| -> io::Result<()> {
        let registry = Registry::open(&root)?;

        registry.register("a")?;
        registry.register("b")?;

        let rows = json!([{
            "id": "task-1",
            "sender": "a",
            "recipient": "b",
            "subject": "subject",
            "content": "content",
            "status": "pending"
        }]);

        fs::write(
            root.join("tasks.json"),
            serde_json::to_vec(&rows).map_err(io::Error::other)?,
        )?;

        let update = |key: &str, status: &str| {
            registry.tasks(
                key,
                &json!({
                    "type": "update_task",
                    "id": "task-1",
                    "status": status,
                    "report": "ok"
                }),
            )
        };

        assert!(update("b", "completed").is_err());
        assert!(update("b", "accepted").is_ok());
        assert!(update("a", "completed").is_err());
        assert!(update("b", "completed").is_ok());
        assert!(update("b", "completed").is_err());

        Ok(())
    })();

    fs::remove_dir_all(&root)?;

    result
}
