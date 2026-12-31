use std::io;

use serde::{Deserialize, Serialize};

use bezotcorp_site_common::{Timestamp, invalid_data};

use crate::graphs::nodes::{NodeBase, NodeId};

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Organization {
    base: NodeBase,
    name: String,
}

impl Organization {
    pub fn new(name: &str) -> io::Result<Self> {
        let organization = Self {
            base: NodeBase::new(),
            name: name.trim().to_string(),
        };

        organization.validate()?;

        Ok(organization)
    }

    pub fn id(&self) -> NodeId {
        self.base.id()
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn created_at(&self) -> Timestamp {
        self.base.created_at()
    }

    pub fn rename(
        &mut self,
        name: &str,
    ) -> io::Result<()> {
        let name = name.trim();

        Self::validate_name(name)?;

        self.name = name.to_string();

        Ok(())
    }

    pub fn validate(&self) -> io::Result<()> {
        Self::validate_name(&self.name)?;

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
