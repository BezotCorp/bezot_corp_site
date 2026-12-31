use std::io;

use serde::{Deserialize, Serialize};

use bezotcorp_site_common::{Timestamp, invalid_input};

use crate::graphs::nodes::{NodeBase, NodeId};

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Permission {
    base: NodeBase,
    name: String,
}

impl Permission {
    pub fn new(name: &str) -> io::Result<Self> {
        if name.is_empty()
            || name.trim() != name
            || name.chars().any(char::is_control)
        {
            return Err(invalid_input("Invalid permission name"));
        }

        Ok(Self {
            base: NodeBase::new(),
            name: name.to_owned(),
        })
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
}
