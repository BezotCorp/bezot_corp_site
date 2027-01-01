use std::io;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use bezotcorp_site_common::{invalid_data, new_uuid, today_yyyy_mm_dd};

use crate::collaborators::{MessageKind, RecordArchive};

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
    notification_pending: bool,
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
        if sender.is_empty() || recipient.is_empty() || sender == recipient {
            return Err(invalid_data("Invalid message participants"));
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
            notification_pending: true,
        })
    }

    pub(crate) fn validate(&self) -> io::Result<()> {
        let valid_key = |key: &str| {
            !key.is_empty()
                && key.len() <= 128
                && key.bytes().all(|byte| {
                    byte.is_ascii_lowercase()
                        || byte.is_ascii_digit()
                        || matches!(byte, b'-' | b'_')
                })
        };
        if !RecordArchive::valid_id(&self.id)
            || !valid_key(&self.sender)
            || !valid_key(&self.recipient)
            || self.sender == self.recipient
            || self.subject.trim().is_empty()
            || self.subject.len() > 160
            || self.content.trim().is_empty()
            || self.content.len() > 4096
            || matches!(self.kind, MessageKind::Reply) != self.reply_to.is_some()
            || self
                .reply_to
                .as_ref()
                .is_some_and(|id| id.trim().is_empty() || id.len() > 64)
        {
            return Err(invalid_data("Invalid stored message"));
        }
        bezotcorp_site_common::CalendarDate::parse(&self.created_at)?;
        Ok(())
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

    pub(crate) fn notification_pending(&self) -> bool {
        self.notification_pending
    }

    pub(crate) fn mark_notified(&mut self) {
        self.notification_pending = false;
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
