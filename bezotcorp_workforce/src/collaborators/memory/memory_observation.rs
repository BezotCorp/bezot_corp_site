use serde::{Deserialize, Serialize};
use serde_json::Value;

use bezotcorp_site_common::today_yyyy_mm_dd;

#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct MemoryObservation {
    date: String,
    action: String,
    success: bool,
    result: Value,
}

impl MemoryObservation {
    pub(crate) fn new(
        action: String,
        success: bool,
        result: Value,
    ) -> Self {
        Self {
            date: today_yyyy_mm_dd(),
            action,
            success,
            result,
        }
    }
}
