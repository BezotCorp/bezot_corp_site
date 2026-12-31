use bezotcorp_common_graph::{CollaboratorAccess, ReportingContext};
use serde::Serialize;

/// What a collaborator does in an organization, as told to them.
#[derive(Debug, Clone, Default, Serialize)]
pub(crate) struct ProfessionalContext {
    organization: String,
    positions: Vec<String>,
    responsibilities: Vec<String>,
    reporting: ReportingContext,
}

impl ProfessionalContext {
    pub(crate) fn new(
        organization: String,
        mut positions: Vec<String>,
        mut responsibilities: Vec<String>,
    ) -> Self {
        for names in [&mut positions, &mut responsibilities] {
            names.sort();
            names.dedup();
        }

        Self {
            organization,
            positions,
            responsibilities,
            reporting: ReportingContext::default(),
        }
    }

    pub(crate) fn from_access(access: &CollaboratorAccess) -> Self {
        Self::new(
            access.organization().to_string(),
            access.positions().iter().cloned().collect(),
            access.responsibilities().iter().cloned().collect(),
        )
    }

    pub(crate) fn with_reporting(mut self, reporting: ReportingContext) -> Self {
        self.reporting = reporting;
        self
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.positions.is_empty() && self.responsibilities.is_empty()
    }

    pub(crate) fn role(&self) -> String {
        self.positions.join(", ")
    }
}
