use std::{fs::OpenOptions, io, path::Path};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use bezotcorp_site_common::invalid_data;
use bezotcorp_site_filesystem::{Directory, File, RelativePath};

const MAXIMUM_EXPERIENCES: usize = 4096;
const MAXIMUM_STORAGE_BYTES: usize = 8 * 1024 * 1024;
const CONTEXT_EXPERIENCES: usize = 16;

#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub(crate) enum Experience {
    AssignmentChanged {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        operation_id: Option<String>,
        date: String,
        previous_organization: String,
        previous_role: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        previous_profile: Option<String>,
        organization: String,
        role: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        profile: Option<String>,
    },

    ContributionSubmitted {
        date: String,
        article_id: String,
        title: String,
        pull_request: String,
    },

    HrRequestSubmitted {
        date: String,
        request_id: String,
        subject: String,
    },

    HrRequestResolved {
        date: String,
        request_id: String,
        status: String,
    },

    Initialized {
        date: String,
        model: String,
    },

    WorkStatusChanged {
        date: String,
        status: String,
        reason: String,
    },
}

impl Experience {
    pub(crate) fn record(
        self,
        directory: &Path,
    ) -> io::Result<()> {
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(directory.join("experiences.lock"))?;
        lock.lock()?;

        let mut experiences = Self::load(directory)?;

        if experiences
            .iter()
            .any(|previous| self.duplicates(previous))
        {
            return Ok(());
        }

        if experiences
            .iter()
            .any(|previous| self.conflicts_with(previous))
        {
            return Err(io::Error::other(
                "Conflicting collaborator experience",
            ));
        }

        experiences.push(self);

        if experiences.len() > MAXIMUM_EXPERIENCES {
            let remove =
                experiences.len() - MAXIMUM_EXPERIENCES;

            experiences.drain(0..remove);
        }

        Self::save(directory, &experiences)
    }

    /// What was lived in one organization, from the directory held there.
    pub(crate) fn context(
        directory: &Path,
    ) -> io::Result<Value> {
        Self::describe(&Self::load(directory)?)
    }

    /// What belongs to the collaborator whatever the organization, from
    /// their personal directory.
    pub(crate) fn personal_context(
        directory: &Path,
    ) -> io::Result<Value> {
        let experiences = Self::load(directory)?
            .into_iter()
            .filter(|experience| {
                matches!(
                    experience,
                    Self::Initialized { .. }
                        | Self::WorkStatusChanged { .. }
                )
            })
            .collect::<Vec<_>>();

        Self::describe(&experiences)
    }

    fn describe(experiences: &[Self]) -> io::Result<Value> {
        let recent = experiences
            .iter()
            .rev()
            .take(CONTEXT_EXPERIENCES)
            .map(|experience| {
                serde_json::to_value(experience)
                    .map_err(invalid_data)
            })
            .collect::<io::Result<Vec<_>>>()?;

        Ok(json!({
            "count": experiences.len(),
            "recent": recent,
        }))
    }

    fn load(directory: &Path) -> io::Result<Vec<Self>> {
        let directory = Directory::open(directory)?;
        let path = RelativePath::new("experiences.json")?;

        if directory.entry_kind(&path)?.is_none() {
            return Ok(Vec::new());
        }

        let content = File::read(&directory, &path)?;

        if content.len() > MAXIMUM_STORAGE_BYTES {
            return Err(invalid_data(
                "Experience storage limit exceeded",
            ));
        }

        let experiences: Vec<Self> =
            serde_json::from_slice(&content).map_err(invalid_data)?;

        if experiences.len() > MAXIMUM_EXPERIENCES {
            return Err(invalid_data(
                "Too many collaborator experiences",
            ));
        }

        Ok(experiences)
    }

    fn save(
        directory: &Path,
        experiences: &[Self],
    ) -> io::Result<()> {
        let directory = Directory::open(directory)?;
        let path = RelativePath::new("experiences.json")?;

        let content =
            serde_json::to_vec_pretty(experiences)
                .map_err(invalid_data)?;

        if content.len() > MAXIMUM_STORAGE_BYTES {
            return Err(invalid_data(
                "Experience storage limit exceeded",
            ));
        }

        File::replace(&directory, &path, &content)
            .map_err(io::Error::from)
    }

    fn duplicates(&self, previous: &Self) -> bool {
        match (self, previous) {
            (
                Self::AssignmentChanged {
                    operation_id: Some(id),
                    ..
                },
                Self::AssignmentChanged {
                    operation_id: Some(previous_id),
                    ..
                },
            ) => id == previous_id
                && serde_json::to_value(self).ok()
                    == serde_json::to_value(previous).ok(),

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
            ) => {
                article_id == previous_article
                    && pull_request == previous_request
            }

            (
                Self::HrRequestSubmitted {
                    request_id,
                    ..
                },
                Self::HrRequestSubmitted {
                    request_id: previous_id,
                    ..
                },
            ) => request_id == previous_id,

            (
                Self::HrRequestResolved {
                    request_id,
                    status,
                    ..
                },
                Self::HrRequestResolved {
                    request_id: previous_id,
                    status: previous_status,
                    ..
                },
            ) => {
                request_id == previous_id
                    && status == previous_status
            }

            (
                Self::Initialized { .. },
                Self::Initialized { .. },
            ) => true,

            _ => false,
        }
    }

    fn conflicts_with(&self, previous: &Self) -> bool {
        match (self, previous) {
            (
                Self::AssignmentChanged {
                    operation_id: Some(id),
                    ..
                },
                Self::AssignmentChanged {
                    operation_id: Some(previous_id),
                    ..
                },
            ) => id == previous_id && !self.duplicates(previous),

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
            ) => {
                article_id == previous_article
                    || pull_request == previous_request
            }

            _ => false,
        }
    }
}
