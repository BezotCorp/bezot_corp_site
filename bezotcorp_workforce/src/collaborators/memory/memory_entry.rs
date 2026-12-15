use std::io;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use bezotcorp_site_common::{invalid_data, today_yyyy_mm_dd};

#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct MemoryEntry {
    topic: String,
    content: String,
    updated_at: String,
    evidence_count: u32,
}

impl MemoryEntry {
    pub(crate) fn new(
        topic: &str,
        content: &str,
        evidence_count: u32,
    ) -> io::Result<Self> {
        let topic = topic.trim();
        let content = content.trim();

        if topic.is_empty() || topic.len() > 160 {
            return Err(invalid_data("Invalid memory topic"));
        }

        if content.is_empty() || content.len() > 2048 {
            return Err(invalid_data("Invalid memory content"));
        }

        Ok(Self {
            topic: topic.to_string(),
            content: content.to_string(),
            updated_at: today_yyyy_mm_dd(),
            evidence_count: evidence_count.max(1),
        })
    }

    pub(crate) fn topic(&self) -> &str {
        &self.topic
    }

    pub(crate) fn evidence_count(&self) -> u32 {
        self.evidence_count
    }

    pub(crate) fn context(&self) -> Value {
        json!({
            "topic": self.topic,
            "content": self.content,
            "updated_at": self.updated_at,
            "evidence_count": self.evidence_count,
        })
    }
}
