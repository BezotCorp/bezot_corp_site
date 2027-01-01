use serde::{Deserialize, Serialize};

/// Only everyday communication and self-service actions are accepted from an
/// authenticated collaborator. No asserted actor or raw CLI command.
#[derive(Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum ProfessionalOperation {
    ListToolRequests {
        offset: usize,
    },
    RequestTool {
        name: String,
        reason: String,
    },
    ListHrRequests {
        offset: usize,
    },
    ReadHrRequest {
        id: String,
    },
    RequestHrInterview {
        subject: String,
        message: String,
    },
    CancelHrRequest {
        id: String,
        reason: String,
    },
    ListCollaborators {
        offset: usize,
    },
    ListMessages {
        offset: usize,
    },
    ReadMessage {
        id: String,
    },
    SendMessage {
        recipient: String,
        subject: String,
        content: String,
    },
    ReplyMessage {
        id: String,
        content: String,
    },
    ListTasks {
        offset: usize,
    },
    ReadTask {
        id: String,
    },
    DelegateTask {
        recipient: String,
        subject: String,
        content: String,
    },
    UpdateTask {
        id: String,
        status: String,
        report: String,
    },
}
