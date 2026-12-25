use serde::Serialize;

use crate::operations::AssignmentKind;
use crate::{EdgeId, NodeId};

/// One valid reason for a collaborator to hold a permission in an
/// organization. A permission is held as long as one justification remains
/// that is not suspended.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Justification {
    pub(crate) organization_id: NodeId,
    pub(crate) collaborator_id: NodeId,
    pub(crate) permission: String,
    pub(crate) source: AssignmentKind,
    pub(crate) assignment_id: EdgeId,
    pub(crate) position: Option<String>,
    pub(crate) responsibility: Option<String>,
    pub(crate) suspended: bool,
}

impl Justification {
    pub fn organization_id(&self) -> NodeId {
        self.organization_id
    }

    pub fn collaborator_id(&self) -> NodeId {
        self.collaborator_id
    }

    pub fn permission(&self) -> &str {
        &self.permission
    }

    pub fn source(&self) -> AssignmentKind {
        self.source
    }

    pub fn assignment_id(&self) -> EdgeId {
        self.assignment_id
    }

    pub fn is_suspended(&self) -> bool {
        self.suspended
    }
}
