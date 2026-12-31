use serde::{Deserialize, Serialize};

use bezotcorp_site_common::Timestamp;

use crate::graphs::edges::{EdgeBase, EdgeId};
use crate::graphs::nodes::NodeId;

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ResponsibilityPermission {
    base: EdgeBase,
    responsibility_id: NodeId,
    permission_id: NodeId,
}

impl ResponsibilityPermission {
    pub fn new(
        responsibility_id: NodeId,
        permission_id: NodeId,
    ) -> Self {
        Self {
            base: EdgeBase::new(),
            responsibility_id,
            permission_id,
        }
    }

    pub fn id(&self) -> EdgeId {
        self.base.id()
    }

    pub fn responsibility_id(&self) -> NodeId {
        self.responsibility_id
    }

    pub fn permission_id(&self) -> NodeId {
        self.permission_id
    }

    pub fn created_at(&self) -> Timestamp {
        self.base.created_at()
    }
}
