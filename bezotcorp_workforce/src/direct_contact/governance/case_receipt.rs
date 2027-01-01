use bezotcorp_common_graph::NodeId;
use serde::{Deserialize, Serialize};

/// An explicit, personal acknowledgement of a case revision.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CaseReceipt {
    pub(crate) actor: NodeId,
    pub(crate) revision: usize,
}
