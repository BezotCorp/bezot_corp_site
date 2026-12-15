use std::{io, path::Path};

use serde::{Deserialize, Serialize};

use bezotcorp_site_common::{invalid_data, PostEditorState};
use bezotcorp_site_filesystem::{Directory, File, RelativePath};

#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct Mission {
    date: String,
    branch: String,
    article: PostEditorState,
    commit_title: String,
    commit_body: String,
    pull_request_body: String,
    #[serde(default)]
    base_commit: Option<String>,
    #[serde(default)]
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

        serde_json::from_slice(&content)
            .map(Some)
            .map_err(invalid_data)
    }

    pub(crate) fn save(&self, directory: &Path) -> io::Result<()> {
        let directory = Directory::open(directory)?;
        let path = RelativePath::new("mission.json")?;
        let content = serde_json::to_vec_pretty(self).map_err(invalid_data)?;

        File::replace(&directory, &path, &content).map_err(io::Error::from)
    }

    pub(crate) fn new(
        date: String,
        branch: String,
        article: PostEditorState,
        commit_title: String,
        commit_body: String,
        pull_request_body: String,
    ) -> Self {
        Self {
            date,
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
