use serde::{Deserialize, Serialize};

use bezotcorp_site_common::Timestamp;

use crate::graphs::nodes::NodeId;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct NodeBase {
    id: NodeId,
    created_at: Timestamp,
}

impl NodeBase {
    pub(crate) fn new() -> Self {
        Self {
            id: NodeId::new(),
            created_at: Timestamp::now(),
        }
    }

    pub(crate) fn restore(
        id: NodeId,
        created_at: Timestamp,
    ) -> Self {
        Self { id, created_at }
    }

    pub(crate) fn id(&self) -> NodeId {
        self.id
    }

    pub(crate) fn created_at(&self) -> Timestamp {
        self.created_at
    }
}
