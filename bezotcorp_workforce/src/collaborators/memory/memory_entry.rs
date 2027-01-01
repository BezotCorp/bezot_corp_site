use std::io;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use bezotcorp_site_common::{invalid_data, today_yyyy_mm_dd};

#[derive(Debug, Clone, Deserialize, Serialize)]
pub(crate) struct MemoryEntry {
    topic: String,
    content: String,
    updated_at: String,
}

impl MemoryEntry {
    pub(crate) fn new(topic: &str, content: &str) -> io::Result<Self> {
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
        })
    }

    pub(crate) fn topic(&self) -> &str {
        &self.topic
    }

    pub(crate) fn validate(&self) -> io::Result<()> {
        if self.topic.trim().is_empty()
            || self.topic.len() > 160
            || self.content.trim().is_empty()
            || self.content.len() > 2048
        {
            return Err(invalid_data("Invalid durable memory"));
        }
        bezotcorp_site_common::CalendarDate::parse(&self.updated_at)?;
        Ok(())
    }

    pub(crate) fn context(&self) -> Value {
        json!({
            "topic": self.topic,
            "content": self.content,
            "updated_at": self.updated_at,
        })
    }
}
