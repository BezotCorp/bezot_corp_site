use std::io;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
pub(crate) enum ForgeKind {
    #[serde(rename = "github")]
    GitHub,

    #[serde(rename = "gitea")]
    Gitea,
}

impl ForgeKind {
    pub(crate) fn parse(value: &str) -> io::Result<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "github" => Ok(Self::GitHub),
            "gitea" => Ok(Self::Gitea),
            _ => Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("Unsupported forge provider: {value}"),
            )),
        }
    }
}
