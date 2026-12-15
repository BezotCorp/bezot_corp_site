use std::io;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use bezotcorp_site_common::{new_uuid, today_yyyy_mm_dd};

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(transparent)]
pub(crate) struct Task {
    row: Value,
}

impl Task {
    pub(crate) fn field<'a>(value: &'a Value, key: &str, maximum: usize) -> io::Result<&'a str> {
        value[key]
            .as_str()
            .map(str::trim)
            .filter(|text| !text.is_empty() && text.len() <= maximum)
            .ok_or_else(|| io::Error::other(format!("Invalid {key}")))
    }

    pub(crate) fn delegation(sender: &str, recipient: &str, subject: &str, content: &str) -> Self {
        Self {
            row: json!({
                "id": new_uuid(),
                "sender": sender,
                "recipient": recipient,
                "subject": subject,
                "content": content,
                "status": "pending",
                "created": today_yyyy_mm_dd(),
            }),
        }
    }

    pub(crate) fn is_active(&self) -> bool {
        self.row["status"] == "pending" || self.row["status"] == "accepted"
    }

    pub(crate) fn is_visible_to(&self, key: &str) -> bool {
        self.row["sender"] == key || self.row["recipient"] == key
    }

    pub(crate) fn has_id(&self, id: &str) -> bool {
        self.row["id"] == id
    }

    pub(crate) fn is_sent_by(&self, key: &str) -> bool {
        self.row["sender"] == key
    }

    pub(crate) fn recipient(&self) -> Option<&str> {
        self.row["recipient"].as_str()
    }

    pub(crate) fn repeats(
        &self,
        sender: &str,
        recipient: &str,
        subject: &str,
        content: &str,
    ) -> bool {
        self.is_active()
            && self.row["sender"] == sender
            && self.row["recipient"] == recipient
            && self.row["subject"] == subject
            && self.row["content"] == content
    }

    pub(crate) fn summary(&self) -> Value {
        json!({
            "id": self.row["id"],
            "sender": self.row["sender"],
            "recipient": self.row["recipient"],
            "subject": self.row["subject"],
            "status": self.row["status"],
        })
    }

    pub(crate) fn to_value(&self) -> Value {
        self.row.clone()
    }

    pub(crate) fn transition(&mut self, key: &str, status: &str, report: &str) -> io::Result<()> {
        let allowed = match status {
            "accepted" | "declined" => {
                self.row["recipient"] == key && self.row["status"] == "pending"
            }

            "completed" => self.row["recipient"] == key && self.row["status"] == "accepted",

            "cancelled" => self.row["sender"] == key && self.is_active(),

            _ => false,
        };

        if !allowed {
            return Err(io::Error::other("Unauthorized task transition"));
        }

        self.row["status"] = json!(status);
        self.row["report"] = json!(report);
        self.row["updated"] = json!(today_yyyy_mm_dd());

        Ok(())
    }
}
