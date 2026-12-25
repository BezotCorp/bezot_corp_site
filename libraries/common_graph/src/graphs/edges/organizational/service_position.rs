use serde::{Deserialize, Serialize};

use crate::graphs::edges::{EdgeBase, EdgeId};
use crate::graphs::nodes::NodeId;

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ServicePosition {
    base: EdgeBase,
    service_id: NodeId,
    position_id: NodeId,
}

impl ServicePosition {
    pub fn new(service_id: NodeId, position_id: NodeId) -> Self {
        Self {
            base: EdgeBase::new(),
            service_id,
            position_id,
        }
    }

    pub fn id(&self) -> EdgeId {
        self.base.id()
    }

    pub fn created_at(&self) -> bezotcorp_site_common::Timestamp {
        self.base.created_at()
    }

    pub fn service_id(&self) -> NodeId {
        self.service_id
    }

    pub fn position_id(&self) -> NodeId {
        self.position_id
    }
}
