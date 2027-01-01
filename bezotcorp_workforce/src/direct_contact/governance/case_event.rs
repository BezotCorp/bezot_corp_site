use bezotcorp_common_graph::NodeId;
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum CaseEvent {
    Response {
        actor: NodeId,
        date: String,
        text: String,
    },
    Proposal {
        actor: NodeId,
        date: String,
        sanction: Option<String>,
        reason: String,
    },
    SubjectReview {
        actor: NodeId,
        date: String,
        contest: bool,
        text: String,
    },
    AssignReviewer {
        actor: NodeId,
        date: String,
        reviewer: NodeId,
    },
    IndependentReview {
        actor: NodeId,
        date: String,
        sanction: Option<String>,
        reason: String,
    },
    ReplaceReviewer {
        actor: NodeId,
        date: String,
        reviewer: NodeId,
        reason: String,
    },
    Appeal {
        actor: NodeId,
        date: String,
        text: String,
    },
    AssignAppealReviewer {
        actor: NodeId,
        date: String,
        reviewer: NodeId,
        reason: String,
    },
    ReplaceAppealReviewer {
        actor: NodeId,
        date: String,
        reviewer: NodeId,
        reason: String,
    },
    AppealReview {
        actor: NodeId,
        date: String,
        sanction: Option<String>,
        reason: String,
    },
    Finalized {
        actor: NodeId,
        date: String,
        reason: String,
    },
    Dismissed {
        actor: NodeId,
        date: String,
        reason: String,
    },
}

impl CaseEvent {
    pub(crate) fn date(&self) -> &str {
        match self {
            Self::Response { date, .. } => date,
            Self::Proposal { date, .. } => date,
            Self::SubjectReview { date, .. } => date,
            Self::AssignReviewer { date, .. } => date,
            Self::IndependentReview { date, .. } => date,
            Self::ReplaceReviewer { date, .. } => date,
            Self::Appeal { date, .. } => date,
            Self::AssignAppealReviewer { date, .. } => date,
            Self::ReplaceAppealReviewer { date, .. } => date,
            Self::AppealReview { date, .. } => date,
            Self::Finalized { date, .. } => date,
            Self::Dismissed { date, .. } => date,
        }
    }
}
