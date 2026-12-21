use std::io;

use serde::{Deserialize, Serialize};

use crate::collaborators::responsibility::Responsibility;
use crate::invalid_input::invalid_input;
use crate::tools::{ToolCatalog, ToolRegistry};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum RoleProfile {
    Editorial,
    General,
}

impl RoleProfile {
    pub(crate) fn parse(value: &str) -> io::Result<Self> {
        match value {
            "general" => Ok(Self::General),
            "editorial" => Ok(Self::Editorial),

            _ => Err(invalid_input(format!(
                "Unknown collaborator role profile: {value}"
            ))),
        }
    }

    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Editorial => "editorial",
            Self::General => "general",
        }
    }

    pub(crate) fn assigned_responsibilities(
        self,
    ) -> &'static [Responsibility] {
        match self {
            Self::General => &[
                Responsibility::PersonalOrganization,
                Responsibility::Communication,
            ],
            Self::Editorial => &[
                Responsibility::PersonalOrganization,
                Responsibility::Communication,
                Responsibility::EditorialManagement,
                Responsibility::Research,
            ],
        }
    }

    pub(crate) fn permissions(self) -> io::Result<Vec<String>> {
        let catalogs: Vec<ToolCatalog> = self
            .assigned_responsibilities()
            .iter()
            .copied()
            .map(Responsibility::catalog)
            .collect();

        let permissions =
            ToolCatalog::merge(catalogs).permission_names();

        ToolRegistry::new(
            ToolCatalog::combined().into_value(),
            &permissions,
        )?;

        Ok(permissions)
    }

    pub(crate) fn responsibilities(self) -> Vec<String> {
        self.assigned_responsibilities()
            .iter()
            .flat_map(|responsibility| responsibility.descriptions())
            .map(|description| (*description).to_string())
            .collect()
    }
}
