use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum Action {
    ListDrafts,
    ReadDraft {
        id: String,
    },
    CreateDraft {
        instructions: String,
    },
    ReviseDraft {
        id: String,
        instructions: String,
    },
    ScheduleDraft {
        id: String,
        date: String,
    },
    UnscheduleDraft {
        id: String,
    },
    AbandonDraft {
        id: String,
    },
    SearchWeb {
        query: String,
    },
    ReadWebPage {
        url: String,
    },
    SubmitDraft {
        id: String,
    },
    ReadReviews,
    ReplyToReview {
        pull_request: u64,
        comment: String,
    },
    UpdatePersona {
        persona: String,
    },
    FinishSession,
}
