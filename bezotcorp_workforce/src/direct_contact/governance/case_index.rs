use std::collections::BTreeSet;

use bezotcorp_common_graph::NodeId;
use serde_json::{Value, json};

use crate::direct_contact::governance::disciplinary_case::DisciplinaryCase;

/// Case routing metadata and authorized listing fields, without evidence,
/// allegations, deliberations or the actual reading receipts.
pub(crate) struct CaseIndex {
    organization: NodeId,
    subject: NodeId,
    opened_by: NodeId,
    reviewer: Option<NodeId>,
    regulation_id: String,
    revision: usize,
    unread: BTreeSet<NodeId>,
    expected: BTreeSet<NodeId>,
    summary: Value,
}

impl CaseIndex {
    pub(crate) fn new(case: &DisciplinaryCase) -> Self {
        let participants = [
            Some(case.subject()),
            Some(case.opened_by()),
            case.reviewer(),
        ];
        let unread = participants
            .into_iter()
            .flatten()
            .filter(|actor| case.unread(*actor))
            .collect();
        let expected = participants
            .into_iter()
            .flatten()
            .filter(|actor| case.action_expected(*actor))
            .collect();
        Self {
            organization: case.organization(),
            subject: case.subject(),
            opened_by: case.opened_by(),
            reviewer: case.reviewer(),
            regulation_id: case.regulation_id().to_owned(),
            revision: case.revision(),
            unread,
            expected,
            summary: case.summary(case.subject()),
        }
    }

    pub(crate) fn organization(&self) -> NodeId {
        self.organization
    }
    pub(crate) fn subject(&self) -> NodeId {
        self.subject
    }
    pub(crate) fn opened_by(&self) -> NodeId {
        self.opened_by
    }
    pub(crate) fn reviewer(&self) -> Option<NodeId> {
        self.reviewer
    }
    pub(crate) fn regulation_id(&self) -> &str {
        &self.regulation_id
    }
    pub(crate) fn revision(&self) -> usize {
        self.revision
    }

    pub(crate) fn archived(&self) -> bool {
        matches!(
            self.summary["state"].as_str(),
            Some("finalized" | "dismissed" | "appeal_resolved")
        )
    }

    pub(crate) fn unread(&self, actor: NodeId) -> bool {
        self.unread.contains(&actor)
    }

    pub(crate) fn summary(&self, actor: NodeId) -> Value {
        let mut summary = self.summary.clone();
        summary["unread"] = json!(self.unread(actor));
        summary["action_expected"] = json!(self.expected.contains(&actor));
        summary["appeal_available"] =
            json!(actor == self.subject && self.summary["appeal_available"] == true);
        summary
    }
}
