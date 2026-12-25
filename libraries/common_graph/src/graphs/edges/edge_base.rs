use serde::{Deserialize, Serialize};

use bezotcorp_site_common::Timestamp;

use crate::graphs::edges::EdgeId;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct EdgeBase {
    id: EdgeId,
    created_at: Timestamp,
}

impl EdgeBase {
    pub(crate) fn new() -> Self {
        Self {
            id: EdgeId::new(),
            created_at: Timestamp::now(),
        }
    }

    pub(crate) fn restore(id: EdgeId, created_at: Timestamp) -> Self {
        Self { id, created_at }
    }

    pub(crate) fn id(&self) -> EdgeId {
        self.id
    }

    pub(crate) fn created_at(&self) -> Timestamp {
        self.created_at
    }
}
