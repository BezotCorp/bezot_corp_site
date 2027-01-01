use serde::{Deserialize, Serialize};
use serde_json::Value;

use bezotcorp_site_common::today_yyyy_mm_dd;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub(crate) struct MemoryObservation {
    date: String,
    action: String,
    success: bool,
    result: Value,
}

impl MemoryObservation {
    pub(crate) fn validate(&self, maximum_bytes: usize) -> std::io::Result<()> {
        bezotcorp_site_common::CalendarDate::parse(&self.date)?;
        if self.action.trim().is_empty()
            || serde_json::to_vec(&self.result)
                .map_err(bezotcorp_site_common::invalid_data)?
                .len()
                > maximum_bytes
        {
            return Err(bezotcorp_site_common::invalid_data(
                "Invalid memory observation",
            ));
        }
        Ok(())
    }

    pub(crate) fn new(action: String, success: bool, result: Value) -> Self {
        Self {
            date: today_yyyy_mm_dd(),
            action,
            success,
            result,
        }
    }
}
