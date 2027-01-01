use std::io;

use serde::{Deserialize, Serialize};

use bezotcorp_site_common::{CalendarDate, Timestamp, invalid_data};

use crate::graphs::edges::legal::contracts::ContractEvent;
use crate::graphs::edges::legal::contracts::ContractStatus;
use crate::graphs::edges::{EdgeBase, EdgeId};
use crate::graphs::nodes::NodeId;

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Contract {
    base: EdgeBase,
    organization_id: NodeId,
    collaborator_id: NodeId,
    starts_at: CalendarDate,
    ends_at: Option<CalendarDate>,
    terms: String,
    events: Vec<ContractEvent>,
}

impl Contract {
    pub fn propose(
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

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn restore(
        id: EdgeId,
        created_at: Timestamp,
        organization_id: NodeId,
        collaborator_id: NodeId,
        starts_at: CalendarDate,
        ends_at: Option<CalendarDate>,
        terms: &str,
        events: Vec<ContractEvent>,
    ) -> io::Result<Self> {
        let contract = Self {
            base: EdgeBase::restore(id, created_at),
            organization_id,
            collaborator_id,
            starts_at,
            ends_at,
            terms: terms.to_string(),
            events,
        };

        contract.validate()?;

        Ok(contract)
    }

    pub fn id(&self) -> EdgeId {
        self.base.id()
    }

    pub(crate) fn created_at(&self) -> Timestamp {
        self.base.created_at()
    }

    pub(crate) fn starts_at(&self) -> &CalendarDate {
        &self.starts_at
    }

    pub(crate) fn ends_at(&self) -> Option<&CalendarDate> {
        self.ends_at.as_ref()
    }

    pub(crate) fn terms(&self) -> &str {
        &self.terms
    }

    pub(crate) fn events(&self) -> &[ContractEvent] {
        &self.events
    }

    pub fn organization_id(&self) -> NodeId {
        self.organization_id
    }

    pub fn collaborator_id(&self) -> NodeId {
        self.collaborator_id
    }

    pub fn status(&self) -> io::Result<ContractStatus> {
        self.events
            .last()
            .map(|event| event.status())
            .ok_or_else(|| invalid_data("Missing contract history"))
    }

    pub fn status_at(&self, date: &str) -> io::Result<Option<ContractStatus>> {
        CalendarDate::parse(date)?;

        Ok(self
            .events
            .iter()
            .rev()
            .find(|event| event.date() <= date)
            .map(|event| event.status()))
    }

    pub fn is_effective_at(&self, date: &str) -> io::Result<bool> {
        CalendarDate::parse(date)?;

        if date < self.starts_at.as_str()
            || self
                .ends_at
                .as_ref()
                .map(CalendarDate::as_str)
                .is_some_and(|end| date > end)
        {
            return Ok(false);
        }

        Ok(self.status_at(date)? == Some(ContractStatus::Accepted))
    }

    pub fn transition(
        &mut self,
        status: ContractStatus,
        date: &str,
        reason: &str,
    ) -> io::Result<()> {
        self.validate()?;
        CalendarDate::parse(date)?;

        let previous = self
            .events
            .last()
            .ok_or_else(|| invalid_data("Missing contract history"))?;

        if !previous.status().permits_transition(status) {
            return Err(invalid_data("Invalid contract transition"));
        }

        if date < previous.date() {
            return Err(invalid_data("Contract history cannot move backwards"));
        }

        if self
            .ends_at
            .as_ref()
            .map(CalendarDate::as_str)
            .is_some_and(|end| date > end)
        {
            return Err(invalid_data("Contract has expired"));
        }

        if self.events.len() >= 4096 {
            return Err(invalid_data("Contract history capacity exceeded"));
        }

        self.events.push(ContractEvent::new(
            self.id(),
            self.events.len(),
            status,
            date,
            reason,
        )?);

        Ok(())
    }

    pub fn validate(&self) -> io::Result<()> {
        if let Some(end) = &self.ends_at
            && end < &self.starts_at
        {
            return Err(invalid_data("Invalid contract validity period"));
        }

        if self.terms.trim().is_empty() || self.terms.len() > 65536 {
            return Err(invalid_data("Invalid contract terms"));
        }

        if self.events.is_empty()
            || self.events.len() > 4096
            || self.events[0].status() != ContractStatus::Proposed
        {
            return Err(invalid_data("Invalid contract history"));
        }

        let mut identifiers = std::collections::BTreeSet::new();
        for (sequence, event) in self.events.iter().enumerate() {
            if !identifiers.insert(event.id().to_string()) {
                return Err(invalid_data("Duplicate contract decision identifier"));
            }
            if sequence > 0 {
                let previous = &self.events[sequence - 1];
                if !previous.status().permits_transition(event.status())
                    || event.date() < previous.date()
                {
                    return Err(invalid_data("Invalid contract history transition"));
                }
            }
            event.validate()?;
            if event.contract_id() != self.id() || event.sequence() != sequence {
                return Err(invalid_data(
                    "Invalid contract decision identity or sequence",
                ));
            }

            if self
                .ends_at
                .as_ref()
                .map(CalendarDate::as_str)
                .is_some_and(|end| event.date() > end)
            {
                return Err(invalid_data("Invalid contract event"));
            }
        }

        Ok(())
    }
}
