use std::{collections::BTreeSet, io};

use serde::{Deserialize, Serialize};

use bezotcorp_site_common::{invalid_data, new_uuid};

use crate::collaborators::CalendarDate;
use crate::collaborators::assignment_target::AssignmentTarget;
use crate::collaborators::contract_assignment::ContractAssignment;
use crate::collaborators::contract_event::ContractEvent;
use crate::collaborators::contract_status::ContractStatus;

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Contract {
    id: String,
    organization_id: String,
    starts_at: String,
    ends_at: Option<String>,
    terms: String,
    events: Vec<ContractEvent>,
    #[serde(default)]
    assignments: Vec<ContractAssignment>,
}

impl Contract {
    pub(crate) fn propose(
        organization_id: &str,
        starts_at: &str,
        ends_at: Option<&str>,
        terms: &str,
        proposed_at: &str,
    ) -> io::Result<Self> {
        let contract = Self {
            id: new_uuid(),
            organization_id: organization_id.trim().to_string(),
            starts_at: starts_at.to_string(),
            ends_at: ends_at.map(str::to_string),
            terms: terms.trim().to_string(),
            assignments: Vec::new(),
            events: vec![ContractEvent::new(
                ContractStatus::Proposed,
                proposed_at,
                "Contract proposed",
            )?],
        };

        contract.validate()?;

        Ok(contract)
    }

    pub(crate) fn id(&self) -> &str {
        &self.id
    }

    pub(crate) fn organization_id(&self) -> &str {
        &self.organization_id
    }

    pub(crate) fn status(&self) -> io::Result<ContractStatus> {
        self.events
            .last()
            .map(|event| event.status())
            .ok_or_else(|| invalid_data("Missing contract history"))
    }

    pub(crate) fn status_at(&self, date: &str) -> io::Result<Option<ContractStatus>> {
        CalendarDate::parse(date)?;

        Ok(self.events.iter().rev()
            .find(|event| event.date() <= date)
            .map(|event| event.status()))
    }

    pub(crate) fn is_effective_at(
        &self,
        date: &str,
    ) -> io::Result<bool> {
        CalendarDate::parse(date)?;

        if date < self.starts_at.as_str()
            || self.ends_at.as_deref().is_some_and(|end| date > end)
        {
            return Ok(false);
        }

        Ok(self.status_at(date)? == Some(ContractStatus::Accepted))
    }

    pub(crate) fn transition(
        &mut self,
        status: ContractStatus,
        date: &str,
        reason: &str,
    ) -> io::Result<()> {
        self.validate()?;
        CalendarDate::parse(date)?;

        let previous = self.events.last()
            .ok_or_else(|| invalid_data("Missing contract history"))?;

        if !previous.status().permits_transition(status) {
            return Err(invalid_data("Invalid contract transition"));
        }

        if date < previous.date() {
            return Err(invalid_data("Contract history cannot move backwards"));
        }

        if self.ends_at.as_deref().is_some_and(|end| date > end) {
            return Err(invalid_data("Contract has expired"));
        }

        if self.events.len() >= 4096 {
            return Err(invalid_data("Contract history capacity exceeded"));
        }

        self.events.push(
            ContractEvent::new(status, date, reason)?,
        );

        Ok(())
    }

    pub(crate) fn assign(
        &mut self,
        target: AssignmentTarget,
        starts_at: &str,
        ends_at: Option<&str>,
        date: &str,
    ) -> io::Result<String> {
        self.validate()?;

        if !matches!(
            self.status()?,
            ContractStatus::Accepted | ContractStatus::Suspended
        ) {
            return Err(invalid_data(
                "Contract must be accepted before attribution",
            ));
        }

        if self.ends_at.as_deref().is_some_and(|end| date > end) {
            return Err(invalid_data("Contract has expired"));
        }

        CalendarDate::parse(date)?;

        if self.events.last().is_some_and(|event| date < event.date()) {
            return Err(invalid_data(
                "Assignment attribution predates the latest contract decision",
            ));
        }

        if self.assignments.len() >= 4096 {
            return Err(invalid_data(
                "Contract assignment capacity exceeded",
            ));
        }

        let assignment = ContractAssignment::new(
            target,
            starts_at,
            ends_at.or(self.ends_at.as_deref()),
            date,
        )?;

        self.validate_assignment(&assignment)?;

        let id = assignment.id().to_string();

        if self.assignments.iter().any(|entry| entry.id() == id) {
            return Err(invalid_data(
                "Assignment identifier collision",
            ));
        }

        self.assignments.push(assignment);

        Ok(id)
    }

    pub(crate) fn revoke_assignment(
        &mut self,
        id: &str,
        date: &str,
        reason: &str,
    ) -> io::Result<()> {
        self.validate()?;

        let assignment = self.assignments
            .iter_mut()
            .find(|assignment| assignment.id() == id)
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::NotFound,
                    "Unknown contract assignment",
                )
            })?;

        assignment.revoke(date, reason)
    }

    pub(crate) fn effective_permissions(
        &self,
        date: &str,
    ) -> io::Result<Vec<String>> {
        if !self.is_effective_at(date)? {
            return Ok(Vec::new());
        }

        let mut permissions = BTreeSet::new();

        for assignment in &self.assignments {
            if assignment.is_effective_at(date)? {
                permissions.extend(
                    assignment.target().permissions()?,
                );
            }
        }

        Ok(permissions.into_iter().collect())
    }

    fn validate_assignment(
        &self,
        assignment: &ContractAssignment,
    ) -> io::Result<()> {
        assignment.validate()?;

        if assignment.starts_at() < self.starts_at.as_str() {
            return Err(invalid_data(
                "Assignment starts before contract",
            ));
        }

        if let Some(contract_end) = self.ends_at.as_deref() {
            if assignment.ends_at()
                .is_none_or(|end| end > contract_end)
                || assignment.attributed_at() > contract_end
            {
                return Err(invalid_data(
                    "Assignment exceeds contract validity",
                ));
            }
        }

        let accepted = self.events.iter().any(|event| {
            event.date() <= assignment.attributed_at()
                && event.status() == ContractStatus::Accepted
        });

        let terminated_before_attribution = self.events.iter().any(|event| {
            event.date() < assignment.attributed_at()
                && event.status() == ContractStatus::Terminated
        });

        if !accepted || terminated_before_attribution {
            return Err(invalid_data(
                "Assignment lacks an accepted contract",
            ));
        }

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
            return Err(invalid_data("Invalid contract identifier"));
        }

        if self.organization_id.is_empty()
            || self.organization_id.len() > 128
            || !self.organization_id.bytes().all(|byte| {
                byte.is_ascii_lowercase()
                    || byte.is_ascii_digit()
                    || matches!(byte, b'-' | b'_')
            })
        {
            return Err(invalid_data("Invalid organization identifier"));
        }

        CalendarDate::parse(&self.starts_at)?;

        if let Some(end) = &self.ends_at {
            CalendarDate::parse(end)?;

            if end < &self.starts_at {
                return Err(invalid_data("Invalid contract validity period"));
            }
        }

        if self.terms.trim().is_empty()
            || self.terms.len() > 65536
        {
            return Err(invalid_data("Invalid contract terms"));
        }

        if self.events.is_empty()
            || self.events.len() > 4096
            || self.events[0].status() != ContractStatus::Proposed
        {
            return Err(invalid_data("Invalid contract history"));
        }

        for event in &self.events {
            event.validate()?;

            if self.ends_at.as_deref().is_some_and(
                |end| event.date() > end,
            ) {
                return Err(invalid_data("Invalid contract event"));
            }
        }

        if self.assignments.len() > 4096 {
            return Err(invalid_data(
                "Too many contract assignments",
            ));
        }

        let mut assignment_ids = BTreeSet::new();

        for assignment in &self.assignments {
            self.validate_assignment(assignment)?;

            if !assignment_ids.insert(assignment.id()) {
                return Err(invalid_data(
                    "Duplicate assignment identifier",
                ));
            }
        }

        for pair in self.events.windows(2) {
            if pair[0].date() > pair[1].date()
                || !pair[0].status().permits_transition(pair[1].status())
            {
                return Err(invalid_data("Inconsistent contract history"));
            }
        }

        Ok(())
    }
}
