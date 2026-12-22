use bezotcorp_site_common::Timestamp;

use serde::{Deserialize, Serialize};

use crate::graphs::nodes::entities::collaborators::CollaboratorKind;
use crate::graphs::nodes::{NodeBase, NodeId};

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Collaborator {
    base: NodeBase,
    kind: CollaboratorKind,
}

impl Collaborator {
    pub(crate) fn new(kind: CollaboratorKind) -> Self {
        Self {
            base: NodeBase::new(),
            kind,
        }
    }

    pub(crate) fn id(&self) -> NodeId {
        self.base.id()
    }

    pub(crate) fn created_at(&self) -> Timestamp {
        self.base.created_at()
    }

    pub(crate) fn kind(&self) -> CollaboratorKind {
        self.kind
    }
}
