use bezotcorp_common_graph::NodeId;
use serde::Deserialize;

use crate::direct_contact::governance::case_event::CaseEvent;

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum CaseAction {
    Response {
        text: String,
    },
    Proposal {
        sanction: Option<String>,
        reason: String,
    },
    SubjectReview {
        contest: bool,
        text: String,
    },
    AssignReviewer {
        reviewer: NodeId,
    },
    IndependentReview {
        sanction: Option<String>,
        reason: String,
    },
    ReplaceReviewer {
        reviewer: NodeId,
        reason: String,
    },
    Appeal {
        text: String,
    },
    AssignAppealReviewer {
        reviewer: NodeId,
        reason: String,
    },
    ReplaceAppealReviewer {
        reviewer: NodeId,
        reason: String,
    },
    AppealReview {
        sanction: Option<String>,
        reason: String,
    },
    Finalized {
        reason: String,
    },
    Dismissed {
        reason: String,
    },
}

impl CaseAction {
    pub(crate) fn into_event(self, actor: NodeId, date: &str) -> CaseEvent {
        let date = date.to_owned();
        match self {
            Self::Response { text } => CaseEvent::Response { actor, date, text },
            Self::Proposal { sanction, reason } => CaseEvent::Proposal {
                actor,
                date,
                sanction,
                reason,
            },
            Self::SubjectReview { contest, text } => CaseEvent::SubjectReview {
                actor,
                date,
                contest,
                text,
            },
            Self::AssignReviewer { reviewer } => CaseEvent::AssignReviewer {
                actor,
                date,
                reviewer,
            },
            Self::IndependentReview { sanction, reason } => CaseEvent::IndependentReview {
                actor,
                date,
                sanction,
                reason,
            },
            Self::ReplaceReviewer { reviewer, reason } => CaseEvent::ReplaceReviewer {
                actor,
                date,
                reviewer,
                reason,
            },
            Self::Appeal { text } => CaseEvent::Appeal { actor, date, text },
            Self::AssignAppealReviewer { reviewer, reason } => CaseEvent::AssignAppealReviewer {
                actor,
                date,
                reviewer,
                reason,
            },
            Self::ReplaceAppealReviewer { reviewer, reason } => CaseEvent::ReplaceAppealReviewer {
                actor,
                date,
                reviewer,
                reason,
            },
            Self::AppealReview { sanction, reason } => CaseEvent::AppealReview {
                actor,
                date,
                sanction,
                reason,
            },
            Self::Finalized { reason } => CaseEvent::Finalized {
                actor,
                date,
                reason,
            },
            Self::Dismissed { reason } => CaseEvent::Dismissed {
                actor,
                date,
                reason,
            },
        }
    }
}
