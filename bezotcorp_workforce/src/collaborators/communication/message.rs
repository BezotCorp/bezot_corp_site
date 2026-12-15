use std::io;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use bezotcorp_site_common::{
    invalid_data, new_uuid, today_yyyy_mm_dd,
};

use crate::collaborators::communication::MessageKind;

#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct Message {
    id: String,
    sender: String,
    recipient: String,
    subject: String,
    content: String,
    kind: MessageKind,
    created_at: String,
    reply_to: Option<String>,
    read: bool,
}

impl Message {
    pub(crate) fn new(
        sender: &str,
        recipient: &str,
        subject: &str,
        content: &str,
        kind: MessageKind,
        reply_to: Option<String>,
    ) -> io::Result<Self> {
        if sender.is_empty()
            || recipient.is_empty()
            || sender == recipient
        {
            return Err(invalid_data(
                "Invalid message participants",
            ));
        }

        if subject.trim().is_empty() || subject.len() > 160 {
            return Err(invalid_data("Invalid message subject"));
        }

        if content.trim().is_empty() || content.len() > 4096 {
            return Err(invalid_data("Invalid message content"));
        }

        Ok(Self {
            id: new_uuid(),
            sender: sender.to_string(),
            recipient: recipient.to_string(),
            subject: subject.trim().to_string(),
            content: content.trim().to_string(),
            kind,
            created_at: today_yyyy_mm_dd(),
            reply_to,
            read: false,
        })
    }

    pub(crate) fn id(&self) -> &str {
        &self.id
    }

    pub(crate) fn sender(&self) -> &str {
        &self.sender
    }

    pub(crate) fn subject(&self) -> &str {
        &self.subject
    }

    pub(crate) fn is_read(&self) -> bool {
        self.read
    }

    pub(crate) fn mark_read(&mut self) {
        self.read = true;
    }

    pub(crate) fn summary(&self) -> Value {
        json!({
            "id": self.id,
            "sender": self.sender,
            "subject": self.subject,
            "kind": self.kind,
            "created_at": self.created_at,
            "read": self.read,
            "reply_to": self.reply_to,
        })
    }
}
