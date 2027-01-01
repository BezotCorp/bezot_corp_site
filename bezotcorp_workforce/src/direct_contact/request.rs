use bezotcorp_common_graph::NodeId;
use serde::Deserialize;

use crate::direct_contact::operation::Operation;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Request {
    pub(crate) token: String,
    pub(crate) expected_actor: Option<NodeId>,
    pub(crate) operation: Operation,
}
