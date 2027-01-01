use std::{io, path::Path};

use bezotcorp_common_graph::NodeId;
use serde_json::Value;

pub(crate) struct Client;

impl Client {
    pub(crate) fn optional(_: &Path, _: NodeId) -> Option<Self> {
        None
    }

    pub(crate) fn is_action(name: &str) -> bool {
        matches!(
            name,
            "list_direct_contacts"
                | "list_direct_contact_updates"
                | "list_active_direct_contacts"
                | "list_archived_direct_contacts"
                | "acknowledge_direct_contact"
                | "read_direct_contact"
                | "submit_direct_contact"
                | "cancel_direct_contact"
                | "respond_direct_contact"
                | "list_private_cases"
                | "list_private_case_updates"
                | "list_active_private_cases"
                | "list_archived_private_cases"
                | "read_private_case"
                | "acknowledge_private_case"
                | "read_internal_regulation"
                | "respond_to_private_case"
                | "review_private_proposal"
                | "appeal_private_case"
                | "independent_private_review"
                | "review_private_appeal"
        )
    }

    pub(crate) fn offer_notification_delivery(&self) -> io::Result<Option<String>> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "Private contact requires Unix",
        ))
    }

    pub(crate) fn complete_notification_delivery(&self, _: &str, _: bool) -> io::Result<()> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "Private contact requires Unix",
        ))
    }

    pub(crate) fn execute(&self, _: &str, _: &Value) -> io::Result<Value> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "Private contact requires Unix",
        ))
    }
}
