use std::fmt;
use std::io;

use serde::{Deserialize, Serialize};

use bezotcorp_site_common::UuidV7;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct NodeId {
    value: UuidV7,
}

impl NodeId {
    // Creating an identity generates a new UUID, not a default value.
    pub fn new() -> Self {
        Self {
            value: UuidV7::new(),
        }
    }

    pub fn parse(value: &str) -> io::Result<Self> {
        Ok(Self {
            value: UuidV7::parse(value)?,
        })
    }
}

impl fmt::Display for NodeId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.value, formatter)
    }
}

impl Default for NodeId {
    fn default() -> Self {
        Self::new()
    }
}
