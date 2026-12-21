use std::io;

use serde::{Deserialize, Serialize};

use crate::collaborators::RoleProfile;
use crate::collaborators::responsibility::Responsibility;
use crate::tools::ToolCatalog;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub(crate) enum AssignmentTarget {
    Position(RoleProfile),
    Responsibility(Responsibility),
}

impl AssignmentTarget {
    pub(crate) fn permissions(self) -> io::Result<Vec<String>> {
        let permissions = self.catalog().permission_names();

        crate::tools::ToolRegistry::new(
            ToolCatalog::combined().into_value(),
            &permissions,
        )?;

        Ok(permissions)
    }

    pub(crate) fn responsibilities(self) -> Vec<Responsibility> {
        match self {
            Self::Position(profile) => {
                profile.assigned_responsibilities().to_vec()
            }
            Self::Responsibility(responsibility) => {
                vec![responsibility]
            }
        }
    }

    pub(crate) fn catalog(self) -> ToolCatalog {
        let catalogs: Vec<ToolCatalog> = self
            .responsibilities()
            .into_iter()
            .map(Responsibility::catalog)
            .collect();

        ToolCatalog::merge(catalogs)
    }
}
