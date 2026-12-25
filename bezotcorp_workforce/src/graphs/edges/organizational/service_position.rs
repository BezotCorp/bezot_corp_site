use serde::{Deserialize, Serialize};

use crate::graphs::edges::{EdgeBase, EdgeId};
use crate::graphs::nodes::NodeId;

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ServicePosition {
    base: EdgeBase,
    service_id: NodeId,
    position_id: NodeId,
}

impl ServicePosition {
    pub(crate) fn new(service_id: NodeId, position_id: NodeId) -> Self {
        Self {
            base: EdgeBase::new(),
            service_id,
            position_id,
        }
    }

    pub(crate) fn id(&self) -> EdgeId {
        self.base.id()
    }

    pub(crate) fn service_id(&self) -> NodeId {
        self.service_id
    }

    pub(crate) fn position_id(&self) -> NodeId {
        self.position_id
    }
}
