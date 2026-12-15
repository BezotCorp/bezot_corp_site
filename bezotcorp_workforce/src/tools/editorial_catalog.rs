use serde_json::{Value, json};

pub(crate) fn editorial_catalog() -> Value {
    json!([
        {"type": "list_drafts"},
        {"type": "read_draft", "id": "draft identifier"},
        {
            "type": "create_draft",
            "instructions": "editorial instructions"
        },
        {
            "type": "revise_draft",
            "id": "draft identifier",
            "instructions": "revision instructions"
        },
        {
            "type": "schedule_draft",
            "id": "draft identifier",
            "date": "YYYY-MM-DD"
        },
        {
            "type": "unschedule_draft",
            "id": "draft identifier"
        },
        {
            "type": "abandon_draft",
            "id": "draft identifier"
        },
        {
            "type": "submit_draft",
            "id": "draft identifier"
        },
        {"type": "finish_session"}
    ])
}
