use std::io;

use bezotcorp_common_graph::NodeId;
use bezotcorp_site_common::{CalendarDate, invalid_data, new_uuid, today_yyyy_mm_dd};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Record {
    id: String,
    owner: NodeId,
    recipient: NodeId,
    subject: String,
    message: String,
    requested_at: String,
    status: String,
    resolved_by: Option<NodeId>,
    resolved_at: Option<String>,
    response: Option<String>,
    owner_acknowledged: bool,
    recipient_acknowledged: bool,
}

impl Record {
    pub(crate) fn new(
        owner: NodeId,
        recipient: NodeId,
        subject: &str,
        message: &str,
    ) -> io::Result<Self> {
        let record = Self {
            id: new_uuid(),
            owner,
            recipient,
            subject: subject.trim().to_string(),
            message: message.trim().to_string(),
            requested_at: today_yyyy_mm_dd(),
            status: "pending".to_string(),
            resolved_by: None,
            resolved_at: None,
            response: None,
            owner_acknowledged: true,
            recipient_acknowledged: owner == recipient,
        };
        record.validate()?;
        Ok(record)
    }

    pub(crate) fn id(&self) -> &str {
        &self.id
    }

    pub(crate) fn visible(&self, actor: NodeId, direction: NodeId) -> bool {
        self.owner == actor || (actor == direction && self.recipient == actor)
    }

    pub(crate) fn owner(&self) -> NodeId {
        self.owner
    }

    pub(crate) fn recipient(&self) -> NodeId {
        self.recipient
    }

    pub(crate) fn status(&self) -> &str {
        &self.status
    }

    pub(crate) fn unread(&self, actor: NodeId) -> bool {
        (actor == self.owner && !self.owner_acknowledged)
            || (actor == self.recipient && !self.recipient_acknowledged)
    }

    /// Only the authenticated participant may acknowledge their current state.
    pub(crate) fn acknowledge(&mut self, actor: NodeId, status: &str) -> io::Result<()> {
        if actor != self.owner && actor != self.recipient {
            return Err(Self::denied());
        }
        if status != self.status {
            return Err(invalid_data(
                "Direct contact status changed; read it before acknowledging",
            ));
        }
        if actor == self.owner {
            self.owner_acknowledged = true;
        }
        if actor == self.recipient {
            self.recipient_acknowledged = true;
        }
        Ok(())
    }

    pub(crate) fn repeats(
        &self,
        owner: NodeId,
        recipient: NodeId,
        subject: &str,
        message: &str,
    ) -> bool {
        self.owner == owner
            && self.recipient == recipient
            && self.status == "pending"
            && self.subject == subject.trim()
            && self.message == message.trim()
    }

    pub(crate) fn summary(&self, actor: NodeId) -> Value {
        json!({
            "id": self.id,
            "owner": self.owner,
            "recipient": self.recipient,
            "subject": self.subject,
            "status": self.status,
            "requested_at": self.requested_at,
            "resolved_at": self.resolved_at,
            "unread": self.unread(actor),
        })
    }

    pub(crate) fn value(&self, actor: NodeId) -> io::Result<Value> {
        let mut value = serde_json::to_value(self).map_err(invalid_data)?;
        let fields = value
            .as_object_mut()
            .ok_or_else(|| invalid_data("Invalid direct contact record"))?;
        fields.remove("owner_acknowledged");
        fields.remove("recipient_acknowledged");
        fields.insert("unread".to_owned(), json!(self.unread(actor)));
        Ok(value)
    }

    pub(crate) fn cancel(&mut self, actor: NodeId, reason: &str) -> io::Result<()> {
        if actor != self.owner {
            return Err(Self::denied());
        }

        self.resolve(actor, "cancelled", reason)
    }

    pub(crate) fn respond(
        &mut self,
        actor: NodeId,
        direction: NodeId,
        accepted: bool,
        response: &str,
    ) -> io::Result<()> {
        if actor != direction || actor != self.recipient {
            return Err(Self::denied());
        }

        self.resolve(
            actor,
            if accepted { "accepted" } else { "declined" },
            response,
        )
    }

    fn resolve(&mut self, actor: NodeId, status: &str, response: &str) -> io::Result<()> {
        let response = response.trim();
        if self.status == status
            && self.resolved_by == Some(actor)
            && self.response.as_deref() == Some(response)
        {
            return Ok(());
        }
        if self.status != "pending" || response.is_empty() || response.len() > 4096 {
            return Err(invalid_data("Invalid direct contact resolution"));
        }

        self.status = status.to_string();
        self.resolved_by = Some(actor);
        self.resolved_at = Some(today_yyyy_mm_dd());
        self.response = Some(response.to_string());
        self.owner_acknowledged = actor == self.owner;
        self.recipient_acknowledged = actor == self.recipient;
        self.validate()
    }

    pub(crate) fn validate(&self) -> io::Result<()> {
        if self.id.is_empty()
            || self.id.len() > 64
            || self.subject.trim().is_empty()
            || self.subject.len() > 256
            || self.message.trim().is_empty()
            || self.message.len() > 8192
        {
            return Err(invalid_data("Invalid direct contact record"));
        }

        let requested_at = CalendarDate::parse(&self.requested_at)?;
        match self.status.as_str() {
            "pending"
                if self.resolved_at.is_none()
                    && self.resolved_by.is_none()
                    && self.response.is_none()
                    && self.owner_acknowledged =>
            {
                Ok(())
            }
            "accepted" | "declined" | "cancelled" => {
                let expected = if self.status == "cancelled" {
                    self.owner
                } else {
                    self.recipient
                };
                let date = self
                    .resolved_at
                    .as_deref()
                    .ok_or_else(|| invalid_data("Missing resolution date"))?;
                let response = self.response.as_deref().unwrap_or_default();
                if self.resolved_by != Some(expected)
                    || self.unread(expected)
                    || CalendarDate::parse(date)? < requested_at
                    || response.trim().is_empty()
                    || response.len() > 4096
                {
                    return Err(invalid_data("Invalid direct contact resolution"));
                }
                Ok(())
            }
            _ => Err(invalid_data("Invalid direct contact status")),
        }
    }

    fn denied() -> io::Error {
        io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Direct contact operation denied",
        )
    }
}
