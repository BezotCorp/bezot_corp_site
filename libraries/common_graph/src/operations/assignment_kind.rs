use serde::Serialize;

/// What a collaborator can be given directly within an organization.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AssignmentKind {
    Position,
    Responsibility,
    Permission,
}

impl AssignmentKind {
    pub const ALL: [Self; 3] = [Self::Position, Self::Responsibility, Self::Permission];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Position => "position",
            Self::Responsibility => "responsibility",
            Self::Permission => "permission",
        }
    }

    pub(crate) fn name_attribute(self) -> &'static str {
        match self {
            Self::Position | Self::Responsibility => "display-name",
            Self::Permission => "permission-name",
        }
    }
}
