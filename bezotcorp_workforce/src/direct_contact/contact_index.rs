use bezotcorp_common_graph::NodeId;
use serde_json::{Value, json};

use crate::direct_contact::record::Record;

/// Only listing and delivery metadata, never the message or response body.
pub(crate) struct ContactIndex {
    owner: NodeId,
    recipient: NodeId,
    status: String,
    owner_unread: bool,
    recipient_unread: bool,
    summary: Value,
}

impl ContactIndex {
    pub(crate) fn new(record: &Record) -> Self {
        Self {
            owner: record.owner(),
            recipient: record.recipient(),
            status: record.status().to_owned(),
            owner_unread: record.unread(record.owner()),
            recipient_unread: record.unread(record.recipient()),
            summary: record.summary(record.owner()),
        }
    }

    pub(crate) fn visible(&self, actor: NodeId, direction: NodeId) -> bool {
        self.owner == actor || (actor == direction && self.recipient == actor)
    }

    pub(crate) fn candidate(&self, actor: NodeId, recipient: NodeId, subject: &str) -> bool {
        self.owner == actor
            && self.recipient == recipient
            && self.status == "pending"
            && self.summary["subject"].as_str() == Some(subject.trim())
    }

    pub(crate) fn archived(&self) -> bool {
        self.status != "pending"
    }

    pub(crate) fn unread(&self, actor: NodeId) -> bool {
        (self.owner == actor && self.owner_unread)
            || (self.recipient == actor && self.recipient_unread)
    }

    pub(crate) fn notification(&self, actor: NodeId) -> Option<&str> {
        self.unread(actor).then_some(self.status.as_str())
    }

    pub(crate) fn summary(&self, actor: NodeId) -> Value {
        let mut summary = self.summary.clone();
        summary["unread"] = json!(self.unread(actor));
        summary
    }
}
