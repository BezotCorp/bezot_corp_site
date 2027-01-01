use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct AttentionEvent {
    sequence: u64,
    kind: String,
    id: String,
    created_at: String,
}

impl AttentionEvent {
    pub(crate) fn new(sequence: u64, kind: &str, id: &str, created_at: String) -> Self {
        Self {
            sequence,
            kind: kind.to_string(),
            id: id.to_string(),
            created_at,
        }
    }

    pub(crate) fn validate(&self) -> std::io::Result<()> {
        if self.sequence == 0 || self.kind.trim().is_empty() || self.id.trim().is_empty() {
            return Err(bezotcorp_site_common::invalid_data(
                "Invalid attention event",
            ));
        }
        bezotcorp_site_common::CalendarDate::parse(&self.created_at)?;
        Ok(())
    }

    pub(crate) fn sequence(&self) -> u64 {
        self.sequence
    }

    pub(crate) fn matches(&self, kind: &str, id: &str) -> bool {
        self.kind == kind && self.id == id
    }
}
