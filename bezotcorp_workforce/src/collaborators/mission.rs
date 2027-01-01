use std::{io, path::Path};

use serde::{Deserialize, Serialize};

use bezotcorp_site_common::{PostEditorState, invalid_data};
use bezotcorp_site_filesystem::{Directory, File, RelativePath};

use crate::collaborators::ContributionTarget;
use crate::collaborators::mission_target::MissionTarget;

#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct Mission {
    date: String,
    target: MissionTarget,
    branch: String,
    article: PostEditorState,
    commit_title: String,
    commit_body: String,
    pull_request_body: String,
    base_commit: Option<String>,
    prepared_tree: Option<String>,
    commit: Option<String>,
    pull_request: Option<String>,
}

impl Mission {
    pub(crate) fn load(directory: &Path) -> io::Result<Option<Self>> {
        let directory = Directory::open(directory)?;
        let path = RelativePath::new("mission.json")?;

        if directory.entry_kind(&path)?.is_none() {
            return Ok(None);
        }

        let content = File::read(&directory, &path)?;

        let mission: Self = serde_json::from_slice(&content).map_err(invalid_data)?;
        mission.validate()?;
        Ok(Some(mission))
    }

    pub(crate) fn save(&self, directory: &Path) -> io::Result<()> {
        self.validate()?;
        let directory = Directory::open(directory)?;
        let path = RelativePath::new("mission.json")?;
        let content = serde_json::to_vec_pretty(self).map_err(invalid_data)?;

        File::replace(&directory, &path, &content).map_err(io::Error::from)
    }

    pub(crate) fn new(
        date: String,
        target: &ContributionTarget,
        branch: String,
        article: PostEditorState,
        commit_title: String,
        commit_body: String,
        pull_request_body: String,
    ) -> Self {
        Self {
            date,
            target: MissionTarget::from_target(target),
            branch,
            article,
            commit_title,
            commit_body,
            pull_request_body,
            base_commit: None,
            prepared_tree: None,
            commit: None,
            pull_request: None,
        }
    }

    fn validate(&self) -> io::Result<()> {
        bezotcorp_site_common::CalendarDate::parse(&self.date)?;
        let valid_hash = |hash: &str| {
            matches!(hash.len(), 40 | 64) && hash.bytes().all(|byte| byte.is_ascii_hexdigit())
        };
        let valid_branch = self.branch.strip_prefix("content/").is_some_and(|suffix| {
            !suffix.is_empty()
                && suffix
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        });
        if !valid_branch
            || self.article.id().trim().is_empty()
            || self.article.date() != self.date
            || self
                .base_commit
                .as_deref()
                .is_none_or(|hash| !valid_hash(hash))
            || self
                .prepared_tree
                .as_deref()
                .is_some_and(|hash| !valid_hash(hash))
            || self.commit.as_deref().is_some_and(|hash| !valid_hash(hash))
            || (self.commit.is_some() && self.prepared_tree.is_none())
            || (self.pull_request.is_some() && self.commit.is_none())
            || self
                .pull_request
                .as_deref()
                .is_some_and(|url| url.trim().is_empty())
        {
            return Err(invalid_data("Invalid editorial mission state"));
        }
        Ok(())
    }

    pub(crate) fn require_target(&self, target: &ContributionTarget) -> io::Result<()> {
        if self.target != MissionTarget::from_target(target) {
            return Err(io::Error::other(
                "Editorial mission belongs to another destination",
            ));
        }
        Ok(())
    }

    pub(crate) fn date(&self) -> &str {
        &self.date
    }

    pub(crate) fn branch(&self) -> &str {
        &self.branch
    }

    pub(crate) fn article(&self) -> &PostEditorState {
        &self.article
    }

    pub(crate) fn commit_title(&self) -> &str {
        &self.commit_title
    }

    pub(crate) fn commit_body(&self) -> &str {
        &self.commit_body
    }

    pub(crate) fn pull_request_body(&self) -> &str {
        &self.pull_request_body
    }

    pub(crate) fn base_commit(&self) -> Option<&str> {
        self.base_commit.as_deref()
    }

    pub(crate) fn prepared_tree(&self) -> Option<&str> {
        self.prepared_tree.as_deref()
    }

    pub(crate) fn record_base_commit(&mut self, commit: String) {
        self.base_commit = Some(commit);
    }

    pub(crate) fn record_prepared_tree(&mut self, tree: String) {
        self.prepared_tree = Some(tree);
    }

    pub(crate) fn commit(&self) -> Option<&str> {
        self.commit.as_deref()
    }

    pub(crate) fn pull_request(&self) -> Option<&str> {
        self.pull_request.as_deref()
    }

    pub(crate) fn record_commit(&mut self, commit: String) {
        self.commit = Some(commit);
    }

    pub(crate) fn record_pull_request(&mut self, url: String) {
        self.pull_request = Some(url);
    }
}
