use serde_json::{json, Value};

const FINISH_SESSION: &str = "finish_session";

pub(crate) struct ToolCatalog {
    definitions: Vec<Value>,
}

impl ToolCatalog {
    pub(crate) fn editorial() -> Self {
        Self::from_definitions(json!(
            [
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
                ]
        ))
    }

    pub(crate) fn personal() -> Self {
        Self::from_definitions(json!(
            [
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
                    },
                    {
                        "type": "list_hr_requests",
                        "offset": 0
                    },
                    {
                        "type": "read_hr_request",
                        "id": "HR request identifier"
                    },
                    {
                        "type": "request_hr_interview",
                        "subject": "subject of the requested discussion",
                        "message": "what you want to discuss with human resources or management"
                    },
                    {
                        "type": "cancel_hr_request",
                        "id": "HR request identifier",
                        "reason": "why the request is cancelled"
                    },
                    {
                        "type": "set_work_status",
                        "status": "working | work_refusal",
                        "reason": "your reason for changing your work status"
                    }
                ]
        ))
    }

    pub(crate) fn communication() -> Self {
        Self::from_definitions(json!(
            [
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
                ]
        ))
    }

    pub(crate) fn web() -> Self {
        Self::from_definitions(json!(
            [
                    {
                        "type": "search_web",
                        "query": "search query"
                    },
                    {
                        "type": "read_web_page",
                        "url": "https://example.com/page"
                    }
                ]
        ))
    }

    pub(crate) fn combined() -> Self {
        Self::merge([
            Self::editorial(),
            Self::personal(),
            Self::communication(),
            Self::web(),
        ])
    }

    pub(crate) fn merge(parts: impl IntoIterator<Item = Self>) -> Self {
        Self {
            definitions: parts
                .into_iter()
                .flat_map(|part| part.definitions)
                .collect(),
        }
    }

    pub(crate) fn without(self, removed: &Self) -> Self {
        let removed = removed.names();

        Self {
            definitions: self
                .definitions
                .into_iter()
                .filter(|definition| {
                    definition["type"]
                        .as_str()
                        .is_none_or(|name| !removed.iter().any(|tool| tool == name))
                })
                .collect(),
        }
    }

    pub(crate) fn names(&self) -> Vec<String> {
        self.definitions
            .iter()
            .filter_map(|definition| definition["type"].as_str())
            .map(str::to_string)
            .collect()
    }

    pub(crate) fn permission_names(&self) -> Vec<String> {
        self.names()
            .into_iter()
            .filter(|name| name != FINISH_SESSION)
            .collect()
    }

    pub(crate) fn sorted_names(&self) -> Vec<String> {
        let mut names = self.names();

        names.sort();
        names.dedup();

        names
    }

    pub(crate) fn into_value(self) -> Value {
        Value::Array(self.definitions)
    }

    fn from_definitions(definitions: Value) -> Self {
        Self {
            definitions: definitions.as_array().cloned().unwrap_or_default(),
        }
    }
}
