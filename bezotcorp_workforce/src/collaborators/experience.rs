use std::{collections::BTreeSet, fs::OpenOptions, io, path::Path};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use bezotcorp_site_common::{invalid_data, today_yyyy_mm_dd};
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
        scope: BTreeSet<String>,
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
        scope: BTreeSet<String>,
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

    /// Events recorded in one journal, regardless of current permissions.
    pub(crate) fn context(directory: &Path, _scope: &BTreeSet<String>) -> io::Result<Value> {
        let today = today_yyyy_mm_dd();
        let mut experiences = Self::load(directory)?;
        experiences.retain(|experience| match experience {
            Self::AssignmentChanged { date, .. } => date <= &today,
            _ => true,
        });
        experiences.sort_by(|left, right| left.date().cmp(right.date()));
        Self::describe(&experiences)
    }

    /// The individual's lived history, including organizational events.
    /// Only the most recent records of each journal need to be held at once.
    pub(crate) fn personal_context(directory: &Path) -> io::Result<Value> {
        let scope = BTreeSet::new();
        let individual = Self::context(directory, &scope)?;
        let mut count = individual["count"].as_u64().unwrap_or_default();
        let mut recent = individual["recent"].as_array().cloned().unwrap_or_default();
        let organizations = directory.join("organizations");

        if organizations.try_exists()? {
            if !organizations.symlink_metadata()?.file_type().is_dir() {
                return Err(invalid_data("Invalid organizational experience directory"));
            }

            let mut partitions = std::fs::read_dir(&organizations)?
                .collect::<Result<Vec<_>, _>>()?;
            partitions.sort_by_key(|entry| entry.file_name());

            for partition in partitions {
                if !partition.file_type()?.is_dir() {
                    return Err(invalid_data("Invalid organizational experience partition"));
                }

                let origin = partition.file_name().into_string()
                    .map_err(|_| invalid_data("Invalid organization identifier"))?;
                bezotcorp_common_graph::NodeId::parse(&origin)?;
                let journal = Self::context(&partition.path(), &scope)?;
                count = count.saturating_add(journal["count"].as_u64().unwrap_or_default());

                for mut event in journal["recent"].as_array().cloned().unwrap_or_default() {
                    event["organization_id"] = json!(&origin);
                    recent.push(event);
                }

                Self::rank_recent(&mut recent);
            }
        }

        Self::rank_recent(&mut recent);
        Ok(json!({ "count": count, "recent": recent }))
    }

    fn rank_recent(recent: &mut Vec<Value>) {
        recent.sort_by(|left, right| {
            right["date"].as_str().cmp(&left["date"].as_str())
        });
        recent.truncate(CONTEXT_EXPERIENCES);
    }

    fn date(&self) -> &str {
        match self {
            Self::AssignmentChanged { date, .. }
            | Self::ContributionSubmitted { date, .. }
            | Self::HrRequestSubmitted { date, .. }
            | Self::HrRequestResolved { date, .. }
            | Self::Initialized { date, .. }
            | Self::WorkStatusChanged { date, .. } => date,
        }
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
                    && serde_json::to_value(self).ok() == serde_json::to_value(previous).ok()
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
