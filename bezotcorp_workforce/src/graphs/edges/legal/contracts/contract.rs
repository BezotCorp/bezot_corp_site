use std::{collections::BTreeSet, io};

use serde::{Deserialize, Serialize};

use bezotcorp_site_common::{invalid_data};

use crate::collaborators::CalendarDate;
use crate::graphs::edges::{EdgeBase, EdgeId};
use crate::graphs::nodes::NodeId;
use crate::collaborators::AssignmentTarget;
use crate::graphs::edges::legal::contracts::ContractAssignment;
use crate::graphs::edges::legal::contracts::ContractEvent;
use crate::graphs::edges::legal::contracts::ContractStatus;

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Contract {
    base: EdgeBase,
    organization_id: NodeId,
    collaborator_id: NodeId,
    starts_at: CalendarDate,
    ends_at: Option<CalendarDate>,
    terms: String,
    events: Vec<ContractEvent>,
    #[serde(default)]
    assignments: Vec<ContractAssignment>,
}

impl Contract {
    pub(crate) fn propose(
        organization_id: NodeId,
        collaborator_id: NodeId,
        starts_at: &str,
        ends_at: Option<&str>,
        terms: &str,
        proposed_at: &str,
    ) -> io::Result<Self> {
        let base = EdgeBase::new();
        let id = base.id();
        let contract = Self {
            base,
            organization_id,
            collaborator_id,
            starts_at: CalendarDate::parse(starts_at)?,
            ends_at: ends_at.map(CalendarDate::parse).transpose()?,
            terms: terms.trim().to_string(),
            assignments: Vec::new(),
            events: vec![ContractEvent::new(
                id,
                0,
                ContractStatus::Proposed,
                proposed_at,
                "Contract proposed",
            )?],
        };

        contract.validate()?;

        Ok(contract)
    }

    pub(crate) fn id(&self) -> EdgeId {
        self.base.id()
    }

    pub(crate) fn organization_id(&self) -> NodeId {
        self.organization_id
    }

    pub(crate) fn collaborator_id(&self) -> NodeId {
        self.collaborator_id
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
            || self.ends_at.as_ref().map(CalendarDate::as_str).is_some_and(|end| date > end)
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

        if self.ends_at.as_ref().map(CalendarDate::as_str).is_some_and(|end| date > end) {
            return Err(invalid_data("Contract has expired"));
        }

        if self.events.len() >= 4096 {
            return Err(invalid_data("Contract history capacity exceeded"));
        }

        self.events.push(
            ContractEvent::new(self.id(), self.events.len(), status, date, reason)?,
        );

        Ok(())
    }

    pub(crate) fn assign(
        &mut self,
        target: AssignmentTarget,
        starts_at: &str,
        ends_at: Option<&str>,
        date: &str,
    ) -> io::Result<EdgeId> {
        self.validate()?;

        if !matches!(
            self.status()?,
            ContractStatus::Accepted | ContractStatus::Suspended
        ) {
            return Err(invalid_data(
                "Contract must be accepted before attribution",
            ));
        }

        if self.ends_at.as_ref().map(CalendarDate::as_str).is_some_and(|end| date > end) {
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
            self.id(),
            target,
            starts_at,
            ends_at.or(self.ends_at.as_ref().map(CalendarDate::as_str)),
            date,
        )?;

        self.validate_assignment(&assignment)?;

        let id = assignment.id();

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
        id: EdgeId,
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
        if assignment.contract_id() != self.id() {
            return Err(invalid_data("Assignment belongs to another contract"));
        }

        if assignment.starts_at() < self.starts_at.as_str() {
            return Err(invalid_data(
                "Assignment starts before contract",
            ));
        }

        if let Some(contract_end) = self.ends_at.as_ref().map(CalendarDate::as_str) {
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

        if let Some(end) = &self.ends_at {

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

        for (sequence, event) in self.events.iter().enumerate() {
            event.validate()?;
            if event.contract_id() != self.id() || event.sequence() != sequence {
                return Err(invalid_data("Invalid contract decision identity or sequence"));
            }

            if self.ends_at.as_ref().map(CalendarDate::as_str).is_some_and(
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
