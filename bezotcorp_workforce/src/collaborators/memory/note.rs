use std::io;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use bezotcorp_site_common::{invalid_data, new_uuid, today_yyyy_mm_dd};

#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct Note {
    id: String,
    title: String,
    content: String,
    created_at: String,
    updated_at: String,
}

impl Note {
    pub(crate) fn new(title: &str, content: &str) -> io::Result<Self> {
        Self::validate(title, content)?;

        let today = today_yyyy_mm_dd();

        Ok(Self {
            id: new_uuid(),
            title: title.trim().to_string(),
            content: content.trim().to_string(),
            created_at: today.clone(),
            updated_at: today,
        })
    }

    pub(crate) fn validate_record(&self) -> io::Result<()> {
        Self::validate(&self.title, &self.content)?;
        if self.id.trim().is_empty()
            || self.id.len() > 64
            || bezotcorp_site_common::CalendarDate::parse(&self.updated_at)?
                < bezotcorp_site_common::CalendarDate::parse(&self.created_at)?
        {
            return Err(invalid_data("Invalid stored note"));
        }
        Ok(())
    }

    pub(crate) fn id(&self) -> &str {
        &self.id
    }

    pub(crate) fn update(&mut self, title: &str, content: &str) -> io::Result<()> {
        Self::validate(title, content)?;

        self.title = title.trim().to_string();
        self.content = content.trim().to_string();
        self.updated_at = today_yyyy_mm_dd();

        Ok(())
    }

    pub(crate) fn summary(&self) -> Value {
        json!({
            "id": self.id,
            "title": self.title,
            "updated_at": self.updated_at,
        })
    }

    fn validate(title: &str, content: &str) -> io::Result<()> {
        if title.trim().is_empty() || title.len() > 160 {
            return Err(invalid_data("Invalid note title"));
        }

        if content.trim().is_empty() || content.len() > 4096 {
            return Err(invalid_data(
                "Note content must contain between 1 and 4096 bytes",
            ));
        }

        Ok(())
    }
}
