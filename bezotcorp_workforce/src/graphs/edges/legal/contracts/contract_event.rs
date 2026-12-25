use std::io;

use serde::{Deserialize, Serialize};

use bezotcorp_site_common::invalid_data;

use crate::collaborators::CalendarDate;
use crate::graphs::edges::{EdgeBase, EdgeId};
use crate::graphs::edges::legal::contracts::ContractStatus;

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ContractEvent {
    base: EdgeBase,
    contract_id: EdgeId,
    sequence: usize,
    status: ContractStatus,
    date: String,
    reason: String,
}

impl ContractEvent {
    pub(crate) fn new(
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
            date: date.to_string(),
            reason: reason.trim().to_string(),
        };

        event.validate()?;

        Ok(event)
    }

    pub(crate) fn id(&self) -> EdgeId {
        self.base.id()
    }

    pub(crate) fn contract_id(&self) -> EdgeId {
        self.contract_id
    }

    pub(crate) fn sequence(&self) -> usize {
        self.sequence
    }

    pub(crate) fn status(&self) -> ContractStatus {
        self.status
    }

    pub(crate) fn date(&self) -> &str {
        &self.date
    }

    pub(crate) fn validate(&self) -> io::Result<()> {
        CalendarDate::parse(&self.date)?;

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
