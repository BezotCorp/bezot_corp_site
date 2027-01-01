use serde::{Deserialize, Serialize};

use crate::collaborators::AttentionEvent;

#[derive(Debug, Default, Deserialize, Serialize)]
pub(crate) struct AttentionState {
    next_sequence: u64,
    acknowledged: u64,
    events: Vec<AttentionEvent>,
}

impl AttentionState {
    pub(crate) fn validate(&self) -> std::io::Result<()> {
        if self.acknowledged > self.next_sequence {
            return Err(bezotcorp_site_common::invalid_data(
                "Invalid attention checkpoint",
            ));
        }
        let mut sequence = self.acknowledged;
        for event in &self.events {
            event.validate()?;
            sequence = sequence
                .checked_add(1)
                .ok_or_else(|| bezotcorp_site_common::invalid_data("Invalid attention sequence"))?;
            if event.sequence() != sequence {
                return Err(bezotcorp_site_common::invalid_data(
                    "Noncontiguous attention sequence",
                ));
            }
        }
        if sequence != self.next_sequence {
            return Err(bezotcorp_site_common::invalid_data(
                "Missing attention events",
            ));
        }
        Ok(())
    }

    pub(crate) fn next_sequence(&self) -> u64 {
        self.next_sequence
    }

    pub(crate) fn acknowledged(&self) -> u64 {
        self.acknowledged
    }

    pub(crate) fn has_event(&self, kind: &str, id: &str) -> bool {
        self.events
            .iter()
            .any(|event| event.sequence() > self.acknowledged && event.matches(kind, id))
    }

    pub(crate) fn append(
        &mut self,
        kind: &str,
        id: &str,
        created_at: String,
    ) -> std::io::Result<()> {
        self.next_sequence = self
            .next_sequence
            .checked_add(1)
            .ok_or_else(|| std::io::Error::other("Attention sequence exhausted"))?;

        self.events.push(AttentionEvent::new(
            self.next_sequence,
            kind,
            id,
            created_at,
        ));

        Ok(())
    }

    pub(crate) fn retain_unacknowledged(&mut self) {
        self.events
            .retain(|event| event.sequence() > self.acknowledged);
    }

    pub(crate) fn event_count(&self) -> usize {
        self.events.len()
    }

    pub(crate) fn acknowledge_through(&mut self, checkpoint: u64) {
        self.acknowledged = checkpoint.min(self.next_sequence);
        self.retain_unacknowledged();
    }
}
