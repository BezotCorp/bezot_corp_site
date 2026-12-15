use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

use bezotcorp_site_common::invalid_data;
use bezotcorp_site_filesystem::{Directory, File, RelativePath};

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

impl Experience {
    pub(crate) fn record(self, directory: &Path) -> io::Result<()> {
        let directory = Directory::open(directory)?;
        let path = RelativePath::new("experiences.json")?;

        let mut experiences: Vec<Self> = if directory.entry_kind(&path)?.is_some() {
            let content = File::read(&directory, &path)?;
            serde_json::from_slice(&content).map_err(invalid_data)?
        } else {
            Vec::new()
        };

        if experiences.iter().any(|previous| self.duplicates(previous)) {
            return Ok(());
        }

        if experiences
            .iter()
            .any(|previous| self.conflicts_with(previous))
        {
            return Err(io::Error::other(
                "Conflicting editorial submission experience",
            ));
        }

        experiences.push(self);

        let content = serde_json::to_vec_pretty(&experiences).map_err(invalid_data)?;

        File::replace(&directory, &path, &content).map_err(io::Error::from)
    }

    fn duplicates(&self, previous: &Self) -> bool {
        match (self, previous) {
            (
                Self::ContributionSubmitted {
                    article_id,
                    pull_request,
                    ..
                },
                Self::ContributionSubmitted {
                    article_id: previous_article,
                    pull_request: previous_request,
                    ..
                },
            ) => article_id == previous_article && pull_request == previous_request,

            (Self::Initialized { .. }, Self::Initialized { .. }) => true,

            _ => false,
        }
    }

    fn conflicts_with(&self, previous: &Self) -> bool {
        match (self, previous) {
            (
                Self::ContributionSubmitted {
                    article_id,
                    pull_request,
                    ..
                },
                Self::ContributionSubmitted {
                    article_id: previous_article,
                    pull_request: previous_request,
                    ..
                },
            ) => article_id == previous_article || pull_request == previous_request,

            _ => false,
        }
    }
}
