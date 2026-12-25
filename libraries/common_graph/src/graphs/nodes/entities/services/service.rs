use std::io;

use serde::{Deserialize, Deserializer, Serialize};

use bezotcorp_site_common::invalid_input;

use crate::graphs::nodes::{NodeBase, NodeId};

#[derive(Debug, Serialize)]
pub struct Service {
    base: NodeBase,
    name: String,
    kind: String,
}

impl Service {
    pub fn new(name: &str, kind: &str) -> io::Result<Self> {
        let name = name.trim().to_owned();
        let kind = kind.trim().to_owned();

        Self::validate_name(&name)?;
        Self::validate_kind(&kind)?;

        Ok(Self {
            base: NodeBase::new(),
            name,
            kind,
        })
    }

    pub fn id(&self) -> NodeId {
        self.base.id()
    }

    pub fn created_at(&self) -> bezotcorp_site_common::Timestamp {
        self.base.created_at()
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn kind(&self) -> &str {
        &self.kind
    }

    pub fn rename(&mut self, name: &str) -> io::Result<()> {
        let name = name.trim().to_owned();

        Self::validate_name(&name)?;

        self.name = name;

        Ok(())
    }

    pub fn change_kind(&mut self, kind: &str) -> io::Result<()> {
        let kind = kind.trim().to_owned();

        Self::validate_kind(&kind)?;

        self.kind = kind;

        Ok(())
    }

    fn validate_name(name: &str) -> io::Result<()> {
        if name.is_empty()
            || name.len() > 256
            || name.trim() != name
            || name.chars().any(char::is_control)
        {
            return Err(invalid_input("Invalid service name"));
        }

        Ok(())
    }

    fn validate_kind(kind: &str) -> io::Result<()> {
        if kind.is_empty()
            || kind.len() > 256
            || kind.trim() != kind
            || kind.chars().any(char::is_control)
        {
            return Err(invalid_input("Invalid service kind"));
        }

        Ok(())
    }
}

impl<'de> Deserialize<'de> for Service {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Representation {
            base: NodeBase,
            name: String,
            kind: String,
        }

        let value = Representation::deserialize(deserializer)?;

        Self::validate_name(&value.name)
            .map_err(serde::de::Error::custom)?;

        Self::validate_kind(&value.kind)
            .map_err(serde::de::Error::custom)?;

        Ok(Self {
            base: value.base,
            name: value.name,
            kind: value.kind,
        })
    }
}
