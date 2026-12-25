use serde::{Deserialize, Serialize};

use crate::graphs::edges::{EdgeBase, EdgeId};
use crate::graphs::nodes::NodeId;

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OrganizationService {
    base: EdgeBase,
    organization_id: NodeId,
    service_id: NodeId,
}

impl OrganizationService {
    pub(crate) fn new(organization_id: NodeId, service_id: NodeId) -> Self {
        Self {
            base: EdgeBase::new(),
            organization_id,
            service_id,
        }
    }

    pub(crate) fn id(&self) -> EdgeId {
        self.base.id()
    }

    pub(crate) fn organization_id(&self) -> NodeId {
        self.organization_id
    }

    pub(crate) fn service_id(&self) -> NodeId {
        self.service_id
    }
}
