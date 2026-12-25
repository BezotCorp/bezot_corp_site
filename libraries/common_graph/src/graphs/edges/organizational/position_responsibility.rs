use serde::{Deserialize, Serialize};

use crate::graphs::edges::{EdgeBase, EdgeId};
use crate::graphs::nodes::NodeId;

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PositionResponsibility {
    base: EdgeBase,
    position_id: NodeId,
    responsibility_id: NodeId,
}

impl PositionResponsibility {
    pub fn new(position_id: NodeId, responsibility_id: NodeId) -> Self {
        Self {
            base: EdgeBase::new(),
            position_id,
            responsibility_id,
        }
    }

    pub fn id(&self) -> EdgeId {
        self.base.id()
    }

    pub fn created_at(&self) -> bezotcorp_site_common::Timestamp {
        self.base.created_at()
    }

    pub fn position_id(&self) -> NodeId {
        self.position_id
    }

    pub fn responsibility_id(&self) -> NodeId {
        self.responsibility_id
    }
}
