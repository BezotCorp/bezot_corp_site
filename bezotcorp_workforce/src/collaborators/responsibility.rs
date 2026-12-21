use serde::{Deserialize, Serialize};

use crate::tools::ToolCatalog;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Responsibility {
    PersonalOrganization,
    Communication,
    EditorialManagement,
    Research,
}

impl Responsibility {
    pub(crate) fn parse(value: &str) -> std::io::Result<Self> {
        match value {
            "personal_organization" => Ok(Self::PersonalOrganization),
            "communication" => Ok(Self::Communication),
            "editorial_management" => Ok(Self::EditorialManagement),
            "research" => Ok(Self::Research),
            _ => Err(crate::invalid_input::invalid_input(
                "Unknown responsibility",
            )),
        }
    }

    pub(crate) fn catalog(self) -> ToolCatalog {
        match self {
            Self::PersonalOrganization => ToolCatalog::personal(),
            Self::Communication => ToolCatalog::communication(),
            Self::EditorialManagement => ToolCatalog::editorial(),
            Self::Research => ToolCatalog::web(),
        }
    }

    pub(crate) fn descriptions(self) -> &'static [&'static str] {
        match self {
            Self::PersonalOrganization => &[
                "Organiser son activité professionnelle",
            ],
            Self::Communication => &[
                "Communiquer avec les autres collaborateurs",
                "Gérer les tâches reçues et déléguées",
            ],
            Self::EditorialManagement => &[
                "Piloter l'activité éditoriale",
                "Créer et réviser les contenus éditoriaux",
                "Planifier les publications",
                "Soumettre les contributions éditoriales",
                "Coordonner le travail éditorial avec les autres collaborateurs",
            ],
            Self::Research => &[
                "Utiliser les ressources autorisées nécessaires à son travail",
            ],
        }
    }
}
