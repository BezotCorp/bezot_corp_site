use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ContractStatus {
    Proposed,
    Accepted,
    Refused,
    Suspended,
    Terminated,
}

impl ContractStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Proposed => "proposed",
            Self::Accepted => "accepted",
            Self::Refused => "refused",
            Self::Suspended => "suspended",
            Self::Terminated => "terminated",
        }
    }

    pub fn parse(value: &str) -> std::io::Result<Self> {
        match value {
            "accepted" => Ok(Self::Accepted),
            "refused" => Ok(Self::Refused),
            "suspended" => Ok(Self::Suspended),
            "terminated" => Ok(Self::Terminated),
            _ => Err(bezotcorp_site_common::invalid_input(
                "Unknown contract decision",
            )),
        }
    }

    pub fn permits_transition(self, next: Self) -> bool {
        matches!(
            (self, next),
            (Self::Proposed, Self::Accepted)
                | (Self::Proposed, Self::Refused)
                | (Self::Proposed, Self::Terminated)
                | (Self::Accepted, Self::Suspended)
                | (Self::Accepted, Self::Terminated)
                | (Self::Suspended, Self::Accepted)
                | (Self::Suspended, Self::Terminated)
        )
    }
}
