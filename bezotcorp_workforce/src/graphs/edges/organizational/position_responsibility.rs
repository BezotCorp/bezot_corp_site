use serde::{Deserialize, Serialize};

use crate::graphs::edges::{EdgeBase, EdgeId};
use crate::graphs::nodes::NodeId;

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PositionResponsibility {
    base: EdgeBase,
    position_id: NodeId,
    responsibility_id: NodeId,
}

impl PositionResponsibility {
    pub(crate) fn new(position_id: NodeId, responsibility_id: NodeId) -> Self {
        Self {
            base: EdgeBase::new(),
            position_id,
            responsibility_id,
        }
    }

    pub(crate) fn id(&self) -> EdgeId {
        self.base.id()
    }

    pub(crate) fn position_id(&self) -> NodeId {
        self.position_id
    }

    pub(crate) fn responsibility_id(&self) -> NodeId {
        self.responsibility_id
    }
}
