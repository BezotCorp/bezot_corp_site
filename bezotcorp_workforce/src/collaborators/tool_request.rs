use std::io;

use serde::{Deserialize, Serialize};

use bezotcorp_site_common::{invalid_data, today_yyyy_mm_dd};

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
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

    pub(crate) fn validate(&self) -> io::Result<()> {
        if self.name.is_empty()
            || self.name != self.name.trim()
            || self.name == "finish_session"
        {
            return Err(invalid_data("Invalid tool request name"));
        }

        if self.reason.is_empty()
            || self.reason != self.reason.trim()
            || self.reason.len() > 1024
        {
            return Err(invalid_data("Invalid tool request reason"));
        }

        if !Self::valid_date(&self.requested_at) {
            return Err(invalid_data("Invalid tool request date"));
        }

        match self.status.as_str() {
            "pending" => {
                if self.resolved_at.is_some() {
                    return Err(invalid_data(
                        "Pending tool request cannot have a resolution date",
                    ));
                }
            }

            "granted" | "declined" | "revoked" => {
                let resolved_at = self
                    .resolved_at
                    .as_deref()
                    .ok_or_else(|| invalid_data("Resolved tool request has no resolution date"))?;

                if !Self::valid_date(resolved_at) {
                    return Err(invalid_data("Invalid tool request resolution date"));
                }
            }

            _ => {
                return Err(invalid_data("Invalid tool request status"));
            }
        }

        Ok(())
    }

    fn valid_date(value: &str) -> bool {
        let bytes = value.as_bytes();

        if bytes.len() != 10
            || bytes[4] != b'-'
            || bytes[7] != b'-'
            || !bytes
                .iter()
                .enumerate()
                .all(|(index, byte)| matches!(index, 4 | 7) || byte.is_ascii_digit())
        {
            return false;
        }

        let Ok(year) = value[0..4].parse::<u32>() else {
            return false;
        };

        let Ok(month) = value[5..7].parse::<u32>() else {
            return false;
        };

        let Ok(day) = value[8..10].parse::<u32>() else {
            return false;
        };

        if year == 0 || !(1..=12).contains(&month) {
            return false;
        }

        let leap_year =
            year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));

        let maximum_day = match month {
            2 if leap_year => 29,
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        };

        (1..=maximum_day).contains(&day)
    }
}
