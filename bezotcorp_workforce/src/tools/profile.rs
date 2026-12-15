use std::io;

use crate::invalid_input::invalid_input;
use crate::tools::{ToolCatalog, ToolRegistry};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Profile {
    Editorial,
    General,
}

impl Profile {
    pub(crate) fn parse(value: &str) -> io::Result<Self> {
        match value {
            "general" => Ok(Self::General),
            "editorial" => Ok(Self::Editorial),

            _ => Err(invalid_input(format!(
                "Unknown collaborator profile: {value}"
            ))),
        }
    }

    pub(crate) fn permissions(self) -> io::Result<Vec<String>> {
        let mut parts = Vec::new();

        if self == Self::Editorial {
            parts.push(ToolCatalog::editorial());
            parts.push(ToolCatalog::web());
        }

        parts.push(ToolCatalog::personal());
        parts.push(ToolCatalog::communication());

        let permissions = ToolCatalog::merge(parts).permission_names();

        ToolRegistry::new(ToolCatalog::combined().into_value(), &permissions)?;

        Ok(permissions)
    }
}
