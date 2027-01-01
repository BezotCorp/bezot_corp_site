#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum CaseState {
    AwaitingResponse,
    Responded,
    Proposed,
    Acknowledged,
    Contested,
    ReviewerAssigned,
    Reviewed,
    Finalized,
    Dismissed,
    Appealed,
    AppealReviewerAssigned,
    AppealResolved,
}

impl CaseState {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::AwaitingResponse => "awaiting_response",
            Self::Responded => "responded",
            Self::Proposed => "proposed",
            Self::Acknowledged => "acknowledged",
            Self::Contested => "contested",
            Self::ReviewerAssigned => "reviewer_assigned",
            Self::Reviewed => "reviewed",
            Self::Finalized => "finalized",
            Self::Dismissed => "dismissed",
            Self::Appealed => "appealed",
            Self::AppealReviewerAssigned => "appeal_reviewer_assigned",
            Self::AppealResolved => "appeal_resolved",
        }
    }
}
