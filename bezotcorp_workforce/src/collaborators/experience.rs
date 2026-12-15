use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub(crate) enum Experience {
    ContributionSubmitted {
        date: String,
        article_id: String,
        title: String,
        pull_request: String,
    },

    Initialized {
        date: String,
        model: String,
    },
}
