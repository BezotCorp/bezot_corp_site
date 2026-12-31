use std::io;

use bezotcorp_common_graph::NodeId;
use serde::{Deserialize, Serialize};

use bezotcorp_site_common::{CalendarDate, invalid_data, new_uuid, today_yyyy_mm_dd};

use crate::collaborators::RecordArchive;

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ToolRequest {
    id: String,
    organization_id: NodeId,
    name: String,
    reason: String,
    status: String,
    requested_at: String,
    resolved_at: Option<String>,
}

impl ToolRequest {
    pub(crate) fn new(organization_id: NodeId, name: &str, reason: &str) -> Self {
        Self {
            id: new_uuid(),
            organization_id,
            name: name.to_string(),
            reason: reason.to_string(),
            status: "pending".to_string(),
            requested_at: today_yyyy_mm_dd(),
            resolved_at: None,
        }
    }

    pub(crate) fn id(&self) -> &str {
        &self.id
    }

    pub(crate) fn organization_id(&self) -> NodeId {
        self.organization_id
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn is_pending(&self) -> bool {
        self.status == "pending"
    }

    pub(crate) fn resolve(&mut self, status: &str) {
        self.status = status.to_string();
        self.resolved_at = Some(today_yyyy_mm_dd());
    }

    pub(crate) fn validate(&self) -> io::Result<()> {
        if !RecordArchive::valid_id(&self.id) {
            return Err(invalid_data("Invalid tool request identifier"));
        }

        if self.name.is_empty() || self.name != self.name.trim() || self.name == "finish_session" {
            return Err(invalid_data("Invalid tool request name"));
        }

        if self.reason.is_empty() || self.reason != self.reason.trim() || self.reason.len() > 1024
        {
            return Err(invalid_data("Invalid tool request reason"));
        }

        CalendarDate::parse(&self.requested_at)?;

        match (self.status.as_str(), self.resolved_at.as_deref()) {
            ("pending", None) => Ok(()),
            ("granted" | "declined", Some(date)) => {
                if CalendarDate::parse(date)? < CalendarDate::parse(&self.requested_at)? {
                    return Err(invalid_data("Tool request resolution predates submission"));
                }
                Ok(())
            }
            _ => Err(invalid_data("Invalid tool request status")),
        }
    }
}
