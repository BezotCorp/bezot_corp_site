use std::fmt;
use std::io;

use serde::{Deserialize, Serialize};
use uuid::{Uuid, Variant, Version};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "Uuid", into = "Uuid")]
pub struct UuidV7 {
    value: Uuid,
}

impl UuidV7 {
    pub fn new() -> Self {
        Self {
            value: Uuid::now_v7(),
        }
    }

    pub fn parse(value: &str) -> io::Result<Self> {
        let value = Uuid::parse_str(value)
            .map_err(crate::invalid_data)?;

        Self::try_from(value)
    }
}

impl Default for UuidV7 {
    fn default() -> Self {
        Self::new()
    }
}

impl TryFrom<Uuid> for UuidV7 {
    type Error = io::Error;

    fn try_from(value: Uuid) -> io::Result<Self> {
        if value.get_version() != Some(Version::SortRand)
            || value.get_variant() != Variant::RFC4122
        {
            return Err(crate::invalid_data(
                "Invalid UUIDv7",
            ));
        }

        Ok(Self { value })
    }
}

impl From<UuidV7> for Uuid {
    fn from(value: UuidV7) -> Self {
        value.value
    }
}

impl fmt::Display for UuidV7 {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.value, formatter)
    }
}
