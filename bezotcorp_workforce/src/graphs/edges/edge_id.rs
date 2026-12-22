use std::fmt;
use std::io;

use serde::{Deserialize, Serialize};

use bezotcorp_site_common::UuidV7;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct EdgeId {
    value: UuidV7,
}

impl EdgeId {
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

impl fmt::Display for EdgeId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.value, formatter)
    }
}
