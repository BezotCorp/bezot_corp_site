use std::io;

use serde::{Deserialize, Serialize};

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

    pub(crate) fn permissions(self) -> io::Result<Vec<String>> {
        let mut parts = vec![
            ToolCatalog::personal(),
            ToolCatalog::communication(),
        ];

        if self == Self::Editorial {
            parts.push(ToolCatalog::editorial());
            parts.push(ToolCatalog::web());
        }

        let permissions = ToolCatalog::merge(parts).permission_names();

        ToolRegistry::new(
            ToolCatalog::combined().into_value(),
            &permissions,
        )?;

        Ok(permissions)
    }

    pub(crate) fn responsibilities(self) -> Vec<String> {
        match self {
            Self::Editorial => [
                "Piloter l'activité éditoriale",
                "Créer et réviser les contenus éditoriaux",
                "Planifier les publications",
                "Soumettre les contributions éditoriales",
                "Coordonner le travail éditorial avec les autres collaborateurs",
            ]
            .into_iter()
            .map(str::to_string)
            .collect(),

            Self::General => [
                "Organiser son activité professionnelle",
                "Communiquer avec les autres collaborateurs",
                "Gérer les tâches reçues et déléguées",
                "Utiliser les ressources autorisées nécessaires à son travail",
            ]
            .into_iter()
            .map(str::to_string)
            .collect(),
        }
    }
}
