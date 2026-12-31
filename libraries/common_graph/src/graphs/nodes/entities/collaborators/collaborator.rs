use bezotcorp_site_common::Timestamp;

use serde::{Deserialize, Serialize};

use crate::graphs::nodes::{CollaboratorKind, NodeBase, NodeId};

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Collaborator {
    base: NodeBase,
    kind: CollaboratorKind,
}

impl Collaborator {
    pub fn new(kind: CollaboratorKind) -> Self {
        Self {
            base: NodeBase::new(),
            kind,
        }
    }

    pub(crate) fn restore(
        id: NodeId,
        created_at: Timestamp,
        kind: CollaboratorKind,
    ) -> Self {
        Self {
            base: NodeBase::restore(id, created_at),
            kind,
        }
    }

    pub fn id(&self) -> NodeId {
        self.base.id()
    }

    pub fn created_at(&self) -> Timestamp {
        self.base.created_at()
    }

    pub fn kind(&self) -> CollaboratorKind {
        self.kind
    }
}
