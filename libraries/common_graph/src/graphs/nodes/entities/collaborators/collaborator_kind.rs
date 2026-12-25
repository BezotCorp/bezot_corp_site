use serde::{Deserialize, Serialize};

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize,
)]
#[serde(rename_all = "snake_case")]
pub enum CollaboratorKind {
    Human,
    #[default]
    ArtificialIntelligence,
}

impl CollaboratorKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Human => "human",
            Self::ArtificialIntelligence => "artificial_intelligence",
        }
    }
}
