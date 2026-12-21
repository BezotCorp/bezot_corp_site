use std::io;

use serde::{Deserialize, Serialize};

use bezotcorp_site_common::{invalid_data, new_uuid};

use crate::collaborators::CalendarDate;
use crate::collaborators::assignment_target::AssignmentTarget;

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ContractAssignment {
    id: String,
    target: AssignmentTarget,
    starts_at: String,
    ends_at: Option<String>,
    attributed_at: String,
    revoked_at: Option<String>,
    revocation_reason: Option<String>,
}

impl ContractAssignment {
    pub(crate) fn new(
        target: AssignmentTarget,
        starts_at: &str,
        ends_at: Option<&str>,
        attributed_at: &str,
    ) -> io::Result<Self> {
        let assignment = Self {
            id: new_uuid(),
            target,
            starts_at: starts_at.to_string(),
            ends_at: ends_at.map(str::to_string),
            attributed_at: attributed_at.to_string(),
            revoked_at: None,
            revocation_reason: None,
        };

        assignment.validate()?;

        Ok(assignment)
    }

    pub(crate) fn id(&self) -> &str {
        &self.id
    }

    pub(crate) fn target(&self) -> AssignmentTarget {
        self.target
    }

    pub(crate) fn starts_at(&self) -> &str {
        &self.starts_at
    }

    pub(crate) fn ends_at(&self) -> Option<&str> {
        self.ends_at.as_deref()
    }

    pub(crate) fn attributed_at(&self) -> &str {
        &self.attributed_at
    }

    pub(crate) fn is_effective_at(
        &self,
        date: &str,
    ) -> io::Result<bool> {
        CalendarDate::parse(date)?;

        Ok(
            date >= self.attributed_at.as_str()
                && date >= self.starts_at.as_str()
                && self.ends_at.as_deref()
                    .is_none_or(|end| date <= end)
                && self.revoked_at.as_deref()
                    .is_none_or(|revoked| date < revoked)
        )
    }

    pub(crate) fn revoke(
        &mut self,
        date: &str,
        reason: &str,
    ) -> io::Result<()> {
        CalendarDate::parse(date)?;

        let reason = reason.trim();

        if self.revoked_at.is_some() {
            return Err(invalid_data(
                "Assignment already revoked",
            ));
        }

        if date < self.attributed_at.as_str() {
            return Err(invalid_data(
                "Revocation predates attribution",
            ));
        }

        if reason.is_empty() || reason.len() > 4096 {
            return Err(invalid_data(
                "Invalid assignment revocation reason",
            ));
        }

        self.revoked_at = Some(date.to_string());
        self.revocation_reason = Some(reason.to_string());

        Ok(())
    }

    pub(crate) fn validate(&self) -> io::Result<()> {
        if self.id.len() != 36
            || !self.id.bytes().enumerate().all(|(index, byte)| {
                if matches!(index, 8 | 13 | 18 | 23) {
                    byte == b'-'
                } else {
                    byte.is_ascii_hexdigit()
                }
            })
        {
            return Err(invalid_data(
                "Invalid assignment identifier",
            ));
        }

        CalendarDate::parse(&self.starts_at)?;
        CalendarDate::parse(&self.attributed_at)?;

        if let Some(end) = &self.ends_at {
            CalendarDate::parse(end)?;

            if end < &self.starts_at
                || end < &self.attributed_at
            {
                return Err(invalid_data(
                    "Invalid assignment validity period",
                ));
            }
        }

        match (&self.revoked_at, &self.revocation_reason) {
            (None, None) => {}

            (Some(date), Some(reason)) => {
                CalendarDate::parse(date)?;

                if date < &self.attributed_at
                    || reason.trim().is_empty()
                    || reason.len() > 4096
                {
                    return Err(invalid_data(
                        "Invalid assignment revocation",
                    ));
                }
            }

            _ => {
                return Err(invalid_data(
                    "Incomplete assignment revocation",
                ));
            }
        }

        self.target.permissions()?;

        Ok(())
    }
}
