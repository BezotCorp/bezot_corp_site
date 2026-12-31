use serde::{Deserialize, Serialize};

use crate::graphs::edges::{EdgeBase, EdgeId};
use crate::graphs::nodes::NodeId;

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OrganizationService {
    base: EdgeBase,
    organization_id: NodeId,
    service_id: NodeId,
}

impl OrganizationService {
    pub fn new(organization_id: NodeId, service_id: NodeId) -> Self {
        Self {
            base: EdgeBase::new(),
            organization_id,
            service_id,
        }
    }

    pub fn id(&self) -> EdgeId {
        self.base.id()
    }

    pub fn created_at(&self) -> bezotcorp_site_common::Timestamp {
        self.base.created_at()
    }

    pub fn organization_id(&self) -> NodeId {
        self.organization_id
    }

    pub fn service_id(&self) -> NodeId {
        self.service_id
    }
}
