use std::{io, path::Path};

use serde::{Deserialize, Serialize};

use bezotcorp_site_common::{invalid_data, Locale, PostEditorState};
use bezotcorp_site_filesystem::{Directory, File, RelativePath};

use crate::collaborators::{Draft, Experience, Mission, ResourcePolicy};

#[derive(Debug, Default, Deserialize, Serialize)]
pub(crate) struct Workspace {
    drafts: Vec<Draft>,
}

impl Workspace {
    pub(crate) fn load(directory: &Path) -> io::Result<Self> {
        let directory = Directory::open(directory)?;
        let path = RelativePath::new("workspace.json")?;
        if directory.entry_kind(&path)?.is_none() {
            return Ok(Self::default());
        }
        let content = File::read(&directory, &path)?;
        serde_json::from_slice(&content).map_err(invalid_data)
    }

    pub(crate) fn save(&self, directory: &Path) -> io::Result<()> {
        let directory = Directory::open(directory)?;
        let path = RelativePath::new("workspace.json")?;
        let content = serde_json::to_vec_pretty(self).map_err(invalid_data)?;
        let policy = ResourcePolicy::default();
        let active_drafts = self.active_draft_count();
        policy.validate_workspace(content.len(), active_drafts)?;
        for draft in &self.drafts {
            let article = serde_json::to_vec(draft.article()).map_err(invalid_data)?;
            policy.validate_article(article.len())?;
        }
        File::replace(&directory, &path, &content).map_err(io::Error::from)
    }

    pub(crate) fn inventory(&self) -> io::Result<serde_json::Value> {
        let drafts: Vec<_> = self
            .drafts
            .iter()
            .filter(|draft| draft.is_editable())
            .map(Draft::summary)
            .collect();
        Ok(serde_json::json!({
            "active_drafts": drafts,
            "active_count": self.active_draft_count(),
            "total_count": self.drafts.len(),
        }))
    }

    pub(crate) fn active_draft_count(&self) -> usize {
        self.drafts
            .iter()
            .filter(|draft| draft.is_editable())
            .count()
    }

    pub(crate) fn create_draft(&mut self, mut article: PostEditorState) -> io::Result<String> {
        if self
            .drafts
            .iter()
            .any(|draft| draft.id() == article.id())
        {
            return Err(io::Error::other("Draft already exists"));
        }
        article.mark_draft();
        let id = article.id().to_string();
        self.drafts.push(Draft::new(article));
        Ok(id)
    }

    pub(crate) fn draft(&self, id: &str) -> io::Result<&Draft> {
        self.drafts
            .iter()
            .find(|draft| draft.id() == id)
            .ok_or_else(|| io::Error::other("Unknown draft"))
    }

    pub(crate) fn revise_draft(&mut self, id: &str, article: PostEditorState) -> io::Result<()> {
        self.find_draft(id)?.revise(article)
    }

    pub(crate) fn schedule_draft(&mut self, id: &str, date: String) -> io::Result<()> {
        self.find_draft(id)?.schedule(date)
    }

    pub(crate) fn unschedule_draft(&mut self, id: &str) -> io::Result<()> {
        self.find_draft(id)?.unschedule()
    }

    pub(crate) fn abandon_draft(&mut self, id: &str) -> io::Result<()> {
        self.find_draft(id)?.abandon()
    }

    pub(crate) fn record_submission(&mut self, id: &str, pull_request: String) -> io::Result<()> {
        self.find_draft(id)?.record_submission(pull_request)
    }

    fn find_draft(&mut self, id: &str) -> io::Result<&mut Draft> {
        self.drafts
            .iter_mut()
            .find(|draft| draft.id() == id)
            .ok_or_else(|| io::Error::other("Unknown draft"))
    }

    pub(crate) fn recover_submission(&mut self, directory: &Path) -> io::Result<()> {
        let Some(mission) = Mission::load(directory)? else {
            return Ok(());
        };

        let Some(url) = mission.pull_request() else {
            return Ok(());
        };

        if mission.commit().is_none() {
            return Err(io::Error::other(
                "Submitted editorial mission has no commit",
            ));
        }

        let article = mission.article();
        let draft = self.draft(article.id())?;

        let requires_save = match draft.submitted_pull_request() {
            Some(previous) if previous == url => false,

            Some(_) => {
                return Err(io::Error::other(
                    "Mission and draft reference different pull requests",
                ));
            }

            None => {
                self.record_submission(article.id(), url.to_string())?;

                true
            }
        };

        Experience::ContributionSubmitted {
            date: mission.date().to_string(),
            article_id: article.id().to_string(),
            title: article.locale(Locale::French).title().to_string(),
            pull_request: url.to_string(),
        }
        .record(directory)?;

        if requires_save {
            self.save(directory)?;
        }

        Ok(())
    }
}
