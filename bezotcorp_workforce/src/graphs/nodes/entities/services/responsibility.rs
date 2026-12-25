use std::io;

use serde::{Deserialize, Deserializer, Serialize};

use bezotcorp_site_common::invalid_input;

use crate::graphs::nodes::{NodeBase, NodeId};
use crate::tools::{ToolCatalog, ToolRegistry};

#[derive(Debug, Serialize)]
pub(crate) struct Responsibility {
    base: NodeBase,
    name: String,
    permissions: Vec<String>,
}

impl Responsibility {
    pub(crate) fn new(name: &str, permissions: Vec<String>) -> io::Result<Self> {
        let name = name.trim().to_owned();
        Self::validate_name(&name)?;
        let permissions = Self::validate_permissions(permissions)?;

        Ok(Self {
            base: NodeBase::new(),
            name,
            permissions,
        })
    }

    pub(crate) fn id(&self) -> NodeId {
        self.base.id()
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn permissions(&self) -> &[String] {
        &self.permissions
    }

    pub(crate) fn rename(&mut self, name: &str) -> io::Result<()> {
        let name = name.trim().to_owned();
        Self::validate_name(&name)?;
        self.name = name;
        Ok(())
    }

    pub(crate) fn replace_permissions(&mut self, permissions: Vec<String>) -> io::Result<()> {
        self.permissions = Self::validate_permissions(permissions)?;
        Ok(())
    }

    fn validate_name(name: &str) -> io::Result<()> {
        if name.is_empty()
            || name.len() > 256
            || name.trim() != name
            || name.chars().any(char::is_control)
        {
            return Err(invalid_input("Invalid responsibility name"));
        }

        Ok(())
    }

    fn validate_permissions(mut permissions: Vec<String>) -> io::Result<Vec<String>> {
        permissions.sort();
        permissions.dedup();
        ToolRegistry::new(ToolCatalog::combined().into_value(), &permissions)?;
        Ok(permissions)
    }
}

impl<'de> Deserialize<'de> for Responsibility {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Representation {
            base: NodeBase,
            name: String,
            permissions: Vec<String>,
        }

        let value = Representation::deserialize(deserializer)?;
        Self::validate_name(&value.name).map_err(serde::de::Error::custom)?;
        let permissions = Self::validate_permissions(value.permissions)
            .map_err(serde::de::Error::custom)?;

        Ok(Self {
            base: value.base,
            name: value.name,
            permissions,
        })
    }
}
