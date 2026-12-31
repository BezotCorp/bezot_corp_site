use std::io;

use bezotcorp_site_common::invalid_input;

use crate::NodeId;

const MAXIMUM_REASON_BYTES: usize = 4096;

/// Who decides, for which organization and why. Every administrative
/// operation receives one and leaves it in the history of the graph.
///
/// The author is only absent when an organization is founded: nobody holds
/// any authority in it yet.
pub struct AdministrativeAct {
    organization: NodeId,
    author: Option<NodeId>,
    reason: String,
}

impl AdministrativeAct {
    pub fn new(organization: NodeId, author: Option<NodeId>, reason: &str) -> io::Result<Self> {
        let reason = reason.trim();

        if reason.is_empty() || reason.len() > MAXIMUM_REASON_BYTES {
            return Err(invalid_input("A decision reason is required"));
        }

        Ok(Self {
            organization,
            author,
            reason: reason.to_string(),
        })
    }

    pub fn organization(&self) -> NodeId {
        self.organization
    }

    pub fn author(&self) -> Option<NodeId> {
        self.author
    }

    pub fn reason(&self) -> &str {
        &self.reason
    }
}
