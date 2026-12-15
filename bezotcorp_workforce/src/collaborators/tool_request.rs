use serde::{Deserialize, Serialize};

use bezotcorp_site_common::today_yyyy_mm_dd;

#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct ToolRequest {
    name: String,
    reason: String,
    status: String,
    requested_at: String,
    resolved_at: Option<String>,
}

impl ToolRequest {
    pub(crate) fn new(name: &str, reason: &str) -> Self {
        Self {
            name: name.to_string(),
            reason: reason.to_string(),
            status: "pending".to_string(),
            requested_at: today_yyyy_mm_dd(),
            resolved_at: None,
        }
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn status(&self) -> &str {
        &self.status
    }

    pub(crate) fn resolve(&mut self, status: &str) {
        self.status = status.to_string();
        self.resolved_at = Some(today_yyyy_mm_dd());
    }
}
