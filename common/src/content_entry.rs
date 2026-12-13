use serde::{Deserialize, Serialize};

use crate::LocalizedContentSummary;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContentEntry {
    pub kind: String,
    pub id: String,
    pub status: String,
    pub locales: Vec<LocalizedContentSummary>,
}
