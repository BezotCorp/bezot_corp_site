use std::io;

use serde::{Deserialize, Serialize};

use bezotcorp_site_common::{
    invalid_data, today_yyyy_mm_dd,
};

use crate::collaborators::CalendarDate;
use crate::graphs::nodes::NodeId;

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Organization {
    id: NodeId,
    name: String,
    created_at: String,
}

impl Organization {
    pub(crate) fn new(name: &str) -> io::Result<Self> {
        let organization = Self {
            id: NodeId::new(),
            name: name.trim().to_string(),
            created_at: today_yyyy_mm_dd(),
        };

        organization.validate()?;

        Ok(organization)
    }

    pub(crate) fn id(&self) -> NodeId {
        self.id
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn created_at(&self) -> &str {
        &self.created_at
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
        Self::validate_name(&self.name)?;
        CalendarDate::parse(&self.created_at)?;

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
