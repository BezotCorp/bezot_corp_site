use std::io;

use serde::{Deserialize, Serialize};

use bezotcorp_site_common::{CalendarDate, Timestamp, invalid_data};

use crate::graphs::edges::{EdgeBase, EdgeId};
use crate::graphs::edges::legal::contracts::ContractStatus;

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ContractEvent {
    base: EdgeBase,
    contract_id: EdgeId,
    sequence: usize,
    status: ContractStatus,
    date: CalendarDate,
    reason: String,
}

impl ContractEvent {
    pub fn new(
        contract_id: EdgeId,
        sequence: usize,
        status: ContractStatus,
        date: &str,
        reason: &str,
    ) -> io::Result<Self> {
        let event = Self {
            base: EdgeBase::new(),
            contract_id,
            sequence,
            status,
            date: CalendarDate::parse(date)?,
            reason: reason.trim().to_string(),
        };

        event.validate()?;

        Ok(event)
    }

    pub(crate) fn restore(
        id: EdgeId,
        created_at: Timestamp,
        contract_id: EdgeId,
        sequence: usize,
        status: ContractStatus,
        date: CalendarDate,
        reason: &str,
    ) -> io::Result<Self> {
        let event = Self {
            base: EdgeBase::restore(id, created_at),
            contract_id,
            sequence,
            status,
            date,
            reason: reason.to_string(),
        };

        event.validate()?;

        Ok(event)
    }

    pub(crate) fn created_at(&self) -> Timestamp {
        self.base.created_at()
    }

    pub(crate) fn reason(&self) -> &str {
        &self.reason
    }

    pub fn id(&self) -> EdgeId {
        self.base.id()
    }

    pub fn contract_id(&self) -> EdgeId {
        self.contract_id
    }

    pub fn sequence(&self) -> usize {
        self.sequence
    }

    pub fn status(&self) -> ContractStatus {
        self.status
    }

    pub fn date(&self) -> &str {
        self.date.as_str()
    }

    pub fn validate(&self) -> io::Result<()> {

        if self.reason.trim().is_empty()
            || self.reason.len() > 4096
        {
            return Err(invalid_data(
                "Invalid contract decision reason",
            ));
        }

        Ok(())
    }
}
