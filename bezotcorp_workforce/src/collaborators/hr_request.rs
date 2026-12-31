use std::io;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use bezotcorp_site_common::{invalid_data, new_uuid, today_yyyy_mm_dd};

use crate::collaborators::{CalendarDate, RecordArchive};

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct HrRequest {
    id: String,
    subject: String,
    message: String,
    status: String,
    requested_at: String,
    resolved_at: Option<String>,
    response: Option<String>,
    submission_pending: bool,
    resolution_pending: bool,
}

impl HrRequest {
    pub(crate) fn new(
        subject: &str,
        message: &str,
    ) -> io::Result<Self> {
        let request = Self {
            id: new_uuid(),
            subject: subject.trim().to_string(),
            message: message.trim().to_string(),
            status: "pending".to_string(),
            requested_at: today_yyyy_mm_dd(),
            resolved_at: None,
            response: None,
            submission_pending: true,
            resolution_pending: false,
        };

        request.validate()?;

        Ok(request)
    }

    pub(crate) fn id(&self) -> &str {
        &self.id
    }

    pub(crate) fn subject(&self) -> &str {
        &self.subject
    }

    pub(crate) fn message(&self) -> &str {
        &self.message
    }

    pub(crate) fn requested_at(&self) -> &str {
        &self.requested_at
    }

    pub(crate) fn resolved_at(&self) -> Option<&str> {
        self.resolved_at.as_deref()
    }

    pub(crate) fn status(&self) -> &str {
        &self.status
    }

    pub(crate) fn resolve(
        &mut self,
        status: &str,
        response: &str,
    ) -> io::Result<()> {
        if self.status == status && self.response.as_deref() == Some(response.trim()) {
            return Ok(());
        }
        if self.status != "pending"
            || !matches!(status, "accepted" | "declined" | "cancelled")
        {
            return Err(io::Error::other(
                "Invalid HR request transition",
            ));
        }

        let response = response.trim();

        if response.is_empty() || response.len() > 4096 {
            return Err(invalid_data("Invalid HR response"));
        }

        self.status = status.to_string();
        self.response = Some(response.to_string());
        self.resolved_at = Some(today_yyyy_mm_dd());
        self.resolution_pending = true;

        self.validate()
    }

    pub(crate) fn submission_pending(&self) -> bool {
        self.submission_pending
    }

    pub(crate) fn resolution_pending(&self) -> bool {
        self.resolution_pending
    }

    pub(crate) fn mark_submission_recorded(&mut self) {
        self.submission_pending = false;
    }

    pub(crate) fn mark_resolution_recorded(&mut self) {
        self.resolution_pending = false;
    }

    pub(crate) fn summary(&self) -> Value {
        json!({
            "id": self.id,
            "subject": self.subject,
            "status": self.status,
            "requested_at": self.requested_at,
            "resolved_at": self.resolved_at,
        })
    }

    pub(crate) fn to_value(&self) -> io::Result<Value> {
        serde_json::to_value(self).map_err(invalid_data)
    }

    pub(crate) fn validate(&self) -> io::Result<()> {
        if !RecordArchive::valid_id(&self.id)
            || self.subject.trim().is_empty()
            || self.subject.len() > 256
            || self.message.trim().is_empty()
            || self.message.len() > 8192
        {
            return Err(invalid_data("Invalid HR request"));
        }

        CalendarDate::parse(&self.requested_at)?;

        match self.status.as_str() {
            "pending" => {
                if self.resolution_pending || self.resolved_at.is_some()
                    || self.response.is_some()
                {
                    return Err(invalid_data(
                        "Pending HR request cannot be resolved",
                    ));
                }
            }

            "accepted" | "declined" | "cancelled" => {
                let resolved_at = self
                    .resolved_at
                    .as_deref()
                    .ok_or_else(|| {
                        invalid_data(
                            "Resolved HR request has no date",
                        )
                    })?;

                if CalendarDate::parse(resolved_at)? < CalendarDate::parse(&self.requested_at)? {
                    return Err(invalid_data("HR resolution predates request"));
                }

                let response = self
                    .response
                    .as_deref()
                    .ok_or_else(|| {
                        invalid_data(
                            "Resolved HR request has no response",
                        )
                    })?;

                if response.trim().is_empty()
                    || response.len() > 4096
                {
                    return Err(invalid_data(
                        "Invalid HR response",
                    ));
                }
            }

            _ => {
                return Err(invalid_data(
                    "Invalid HR request status",
                ));
            }
        }

        Ok(())
    }
}
