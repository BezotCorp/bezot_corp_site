use std::io;

use serde::{Deserialize, Deserializer, Serialize};

use bezotcorp_site_common::invalid_input;

use crate::graphs::nodes::{NodeBase, NodeId};

#[derive(Debug, Serialize)]
pub(crate) struct Organization {
    base: NodeBase,
    name: String,
}

impl Organization {
    pub(crate) fn new(name: &str) -> io::Result<Self> {
        let name = name.trim().to_owned();

        Self::validate_name(&name)?;

        Ok(Self {
            base: NodeBase::new(),
            name,
        })
    }

    pub(crate) fn id(&self) -> NodeId {
        self.base.id()
    }

    pub(crate) fn created_at(&self) -> bezotcorp_site_common::Timestamp {
        self.base.created_at()
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn rename(&mut self, name: &str) -> io::Result<()> {
        let name = name.trim().to_owned();

        Self::validate_name(&name)?;

        self.name = name;

        Ok(())
    }

    fn validate_name(name: &str) -> io::Result<()> {
        if name.is_empty()
            || name.len() > 256
            || name.trim() != name
            || name.chars().any(char::is_control)
        {
            return Err(invalid_input("Invalid organization name"));
        }

        Ok(())
    }
}

impl<'de> Deserialize<'de> for Organization {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Representation {
            base: NodeBase,
            name: String,
        }

        let value = Representation::deserialize(deserializer)?;

        Self::validate_name(&value.name)
            .map_err(serde::de::Error::custom)?;

        Ok(Self {
            base: value.base,
            name: value.name,
        })
    }
}
