use std::collections::BTreeSet;

use crate::NodeId;
use crate::operations::Justification;

/// What a collaborator holds in one organization at a given date: positions,
/// responsibilities, and every valid source of every permission.
#[derive(Debug, Clone)]
pub struct CollaboratorAccess {
    pub(crate) organization_id: NodeId,
    pub(crate) organization: String,
    pub(crate) collaborator_id: NodeId,
    pub(crate) collaborator: String,
    pub(crate) positions: BTreeSet<String>,
    pub(crate) responsibilities: BTreeSet<String>,
    pub(crate) justifications: Vec<Justification>,
}

impl CollaboratorAccess {
    pub fn organization_id(&self) -> NodeId {
        self.organization_id
    }

    /// Name of the organization.
    pub fn organization(&self) -> &str {
        &self.organization
    }

    pub fn collaborator_id(&self) -> NodeId {
        self.collaborator_id
    }

    /// Key of the collaborator.
    pub fn collaborator(&self) -> &str {
        &self.collaborator
    }

    pub fn positions(&self) -> &BTreeSet<String> {
        &self.positions
    }

    pub fn responsibilities(&self) -> &BTreeSet<String> {
        &self.responsibilities
    }

    /// Suspended sources are included and marked.
    pub fn justifications(&self) -> &[Justification] {
        &self.justifications
    }
}
