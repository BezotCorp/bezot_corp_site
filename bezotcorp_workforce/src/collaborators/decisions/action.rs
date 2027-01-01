use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum Action {
    ListDrafts,
    ReadDraft { id: String },
    CreateDraft { instructions: String },
    ReviseDraft { id: String, instructions: String },
    ScheduleDraft { id: String, date: String },
    UnscheduleDraft { id: String },
    AbandonDraft { id: String },
    SubmitDraft { id: String },
    FinishSession,
}
