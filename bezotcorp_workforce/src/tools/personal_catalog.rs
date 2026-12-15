use serde_json::{Value, json};

pub(crate) fn personal_catalog() -> Value {
    json!([
        {
            "type": "list_notes",
            "offset": 0
        },
        {
            "type": "read_note",
            "id": "note identifier"
        },
        {
            "type": "create_note",
            "title": "short title",
            "content": "information to remember"
        },
        {
            "type": "update_note",
            "id": "note identifier",
            "title": "short title",
            "content": "updated information"
        },
        {
            "type": "delete_note",
            "id": "note identifier"
        },
        {
            "type": "list_tool_requests"
        },
        {
            "type": "request_tool",
            "name": "registered tool name",
            "reason": "why this capability is needed"
        }
    ])
}

pub(crate) fn communication_catalog() -> Value {
    json!([
        {
            "type": "list_collaborators",
            "offset": 0
        },
        {
            "type": "list_messages",
            "offset": 0
        },
        {
            "type": "read_message",
            "id": "message identifier"
        },
        {
            "type": "send_message",
            "recipient": "collaborator key",
            "subject": "subject",
            "content": "message"
        },
        {
            "type": "list_tasks",
            "offset": 0
        },
        {
            "type": "read_task",
            "id": "task identifier"
        },
        {
            "type": "update_task",
            "id": "task identifier",
            "status": "accepted | declined | completed | cancelled",
            "report": "reason or result"
        },
        {
            "type": "delegate_task",
            "recipient": "collaborator key",
            "subject": "task title",
            "content": "task description and expected result"
        },
        {
            "type": "reply_message",
            "id": "message identifier",
            "content": "reply"
        }
    ])
}
