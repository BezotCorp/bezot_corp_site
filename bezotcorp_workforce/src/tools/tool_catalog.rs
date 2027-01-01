use std::io;

use serde_json::{Value, json};

use crate::direct_contact::Client;
use crate::invalid_input::invalid_input;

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
        Self::merge([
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
                            "type": "list_tool_requests",
                            "offset": 0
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
            )),
            Self::direct_contact(),
        ])
    }

    pub(crate) fn direct_contact() -> Self {
        Self::from_definitions(json!([
            {"type": "list_direct_contacts", "offset": 0},
            {"type": "list_direct_contact_updates", "offset": 0},
            {"type": "list_active_direct_contacts", "offset": 0},
            {"type": "list_archived_direct_contacts", "offset": 0},
            {"type": "acknowledge_direct_contact", "id": "request identifier", "status": "exact status you have read"},
            {"type": "read_direct_contact", "id": "request identifier", "offset": 0, "stamp": "null on first page; then the previous page stamp"},
            {"type": "submit_direct_contact", "subject": "subject", "message": "private message"},
            {"type": "cancel_direct_contact", "id": "request identifier", "reason": "reason"},
            {"type": "respond_direct_contact", "id": "request identifier", "accepted": true, "response": "direction response; designated recipient only"},
            {"type": "list_private_cases", "offset": 0},
            {"type": "list_private_case_updates", "offset": 0},
            {"type": "list_active_private_cases", "offset": 0},
            {"type": "list_archived_private_cases", "offset": 0},
            {"type": "read_private_case", "id": "case identifier", "offset": 0, "stamp": "null on first page; then the previous page stamp"},
            {"type": "acknowledge_private_case", "id": "case identifier", "revision": 1},
            {"type": "read_internal_regulation", "id": "regulation version identifier", "offset": 0, "stamp": "null on first page; then the previous page stamp"},
            {"type": "respond_to_private_case", "id": "case identifier", "expected_revision": 1, "text": "your response"},
            {"type": "review_private_proposal", "id": "case identifier", "expected_revision": 1, "contest": true, "text": "your position"},
            {"type": "appeal_private_case", "id": "case identifier", "expected_revision": 1, "text": "your appeal"},
            {"type": "independent_private_review", "id": "case identifier", "expected_revision": 1, "sanction": "permitted sanction code or null", "reason": "independent review; assigned reviewer only"},
            {"type": "review_private_appeal", "id": "case identifier", "expected_revision": 1, "sanction": "permitted sanction code or null", "reason": "appeal review; assigned reviewer only"}
        ]))
    }

    /// The individual session has no organization or professional tools.
    pub(crate) fn individual() -> Self {
        Self {
            definitions: Self::personal()
                .definitions
                .into_iter()
                .filter(|definition| definition["type"].as_str().is_some_and(Self::is_individual))
                .collect(),
        }
    }

    fn is_individual(name: &str) -> bool {
        Client::is_action(name)
            || matches!(
                name,
                "list_notes"
                    | "read_note"
                    | "create_note"
                    | "update_note"
                    | "delete_note"
                    | "set_work_status"
            )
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

    pub(crate) fn names(&self) -> Vec<String> {
        self.definitions
            .iter()
            .filter_map(|definition| definition["type"].as_str())
            .map(str::to_string)
            .collect()
    }

    /// Individual self-management actions are not granted by a position.
    /// They cannot operate on another collaborator or organizational resource.
    pub(crate) fn is_intrinsic(name: &str) -> bool {
        Client::is_action(name)
            || Self::is_professional_self_service(name)
            || matches!(
                name,
                "list_notes"
                    | "read_note"
                    | "create_note"
                    | "update_note"
                    | "delete_note"
                    | "set_work_status"
            )
    }

    pub(crate) fn is_professional_self_service(name: &str) -> bool {
        matches!(
            name,
            "list_hr_requests"
                | "read_hr_request"
                | "request_hr_interview"
                | "cancel_hr_request"
                | "list_tool_requests"
                | "request_tool"
        )
    }

    pub(crate) fn permission_names(&self) -> Vec<String> {
        self.names()
            .into_iter()
            .filter(|name| name != FINISH_SESSION && !Self::is_intrinsic(name))
            .collect()
    }

    /// Refuses a name that no tool of the catalog bears.
    pub(crate) fn require_permission(&self, name: &str) -> io::Result<()> {
        if self.permission_names().iter().any(|tool| tool == name) {
            return Ok(());
        }

        Err(invalid_input(format!("Unknown tool permission: {name}")))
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
