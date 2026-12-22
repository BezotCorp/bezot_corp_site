use std::fmt;
use std::io;

use serde::{Deserialize, Serialize};

use bezotcorp_site_common::UuidV7;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct NodeId {
    value: UuidV7,
}

impl NodeId {
    pub(crate) fn new() -> Self {
        Self {
            value: UuidV7::new(),
        }
    }

    pub(crate) fn parse(value: &str) -> io::Result<Self> {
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
