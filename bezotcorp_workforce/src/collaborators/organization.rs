use std::io;

use serde::{Deserialize, Serialize};

use bezotcorp_site_common::{
    invalid_data, new_uuid, today_yyyy_mm_dd,
};

use crate::collaborators::CalendarDate;

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Organization {
    id: String,
    name: String,
    created_at: String,
}

impl Organization {
    pub(crate) fn new(name: &str) -> io::Result<Self> {
        let organization = Self {
            id: new_uuid(),
            name: name.trim().to_string(),
            created_at: today_yyyy_mm_dd(),
        };

        organization.validate()?;

        Ok(organization)
    }

    pub(crate) fn id(&self) -> &str {
        &self.id
    }

    pub(crate) fn rename(
        &mut self,
        name: &str,
    ) -> io::Result<()> {
        let name = name.trim();

        Self::validate_name(name)?;

        self.name = name.to_string();

        Ok(())
    }

    pub(crate) fn validate(&self) -> io::Result<()> {
        Self::validate_id(&self.id)?;
        Self::validate_name(&self.name)?;
        CalendarDate::parse(&self.created_at)?;

        Ok(())
    }

    pub(crate) fn validate_id(id: &str) -> io::Result<()> {
        let bytes = id.as_bytes();

        if bytes.len() != 36
            || bytes[14] != b'7'
            || !matches!(bytes[19], b'8' | b'9' | b'a' | b'b')
            || !bytes.iter().enumerate().all(|(index, byte)| {
                if matches!(index, 8 | 13 | 18 | 23) {
                    *byte == b'-'
                } else {
                    byte.is_ascii_digit()
                        || matches!(*byte, b'a'..=b'f')
                }
            })
        {
            return Err(invalid_data(
                "Invalid organization UUIDv7",
            ));
        }

        Ok(())
    }

    fn validate_name(name: &str) -> io::Result<()> {
        if name.is_empty()
            || name.len() > 256
            || name.trim() != name
            || name.chars().any(char::is_control)
        {
            return Err(invalid_data(
                "Invalid organization name",
            ));
        }

        Ok(())
    }
}
