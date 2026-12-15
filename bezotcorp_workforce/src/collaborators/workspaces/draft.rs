use std::io;

use serde::{Deserialize, Serialize};

use bezotcorp_site_common::PostEditorState;

#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct Draft {
    article: PostEditorState,
    scheduled_date: Option<String>,
    submitted_pull_request: Option<String>,
    abandoned: bool,
}

impl Draft {
    pub(crate) fn new(article: PostEditorState) -> Self {
        Self {
            article,
            scheduled_date: None,
            submitted_pull_request: None,
            abandoned: false,
        }
    }

    pub(crate) fn summary(&self) -> serde_json::Value {
        serde_json::json!({
            "id": self.article.id,
            "title": self.article.fr.title,
            "scheduled_date": self.scheduled_date,
            "submitted_pull_request": self.submitted_pull_request,
            "abandoned": self.abandoned,
        })
    }

    pub(crate) fn id(&self) -> &str {
        &self.article.id
    }

    pub(crate) fn article(&self) -> &PostEditorState {
        &self.article
    }

    pub(crate) fn require_submittable(
        &self,
        today: &str,
    ) -> io::Result<()> {
        self.require_editable()?;

        if self.scheduled_date.as_deref()
            .is_some_and(|date| date > today)
        {
            return Err(io::Error::other(
                "Draft is scheduled for a future date",
            ));
        }

        Ok(())
    }

    pub(crate) fn submitted_pull_request(
        &self,
    ) -> Option<&str> {
        self.submitted_pull_request.as_deref()
    }

    pub(crate) fn is_editable(&self) -> bool {
        !self.abandoned
            && self.submitted_pull_request.is_none()
    }

    pub(crate) fn revise(
        &mut self,
        mut article: PostEditorState,
    ) -> io::Result<()> {
        self.require_editable()?;

        article.id = self.article.id.clone();
        article.author = self.article.author.clone();
        article.date = self.article.date.clone();
        article.status = "draft".to_string();

        self.article = article;

        Ok(())
    }

    pub(crate) fn schedule(
        &mut self,
        date: String,
    ) -> io::Result<()> {
        self.require_editable()?;
        self.scheduled_date = Some(date);

        Ok(())
    }

    pub(crate) fn unschedule(&mut self) -> io::Result<()> {
        self.require_editable()?;
        self.scheduled_date = None;

        Ok(())
    }

    pub(crate) fn abandon(&mut self) -> io::Result<()> {
        self.require_editable()?;
        self.scheduled_date = None;
        self.abandoned = true;

        Ok(())
    }

    pub(crate) fn record_submission(
        &mut self,
        pull_request: String,
    ) -> io::Result<()> {
        if pull_request.trim().is_empty() {
            return Err(io::Error::other(
                "Missing editorial pull request URL",
            ));
        }

        if let Some(previous) = self.submitted_pull_request() {
            if previous == pull_request {
                return Ok(());
            }

            return Err(io::Error::other(
                "Draft already belongs to another pull request",
            ));
        }

        self.require_editable()?;
        self.submitted_pull_request = Some(pull_request);

        Ok(())
    }

    fn require_editable(&self) -> io::Result<()> {
        if !self.is_editable() {
            return Err(io::Error::other(
                "Draft is no longer editable",
            ));
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use bezotcorp_site_common::PostEditorState;

    use crate::collaborators::workspaces::Draft;

    #[test]
    fn repeated_submission_is_idempotent() {
        let mut draft = Draft::new(PostEditorState::default());

        let url = "https://github.com/example/site/pull/42";

        draft.record_submission(url.to_string()).unwrap();
        draft.record_submission(url.to_string()).unwrap();

        assert_eq!(draft.submitted_pull_request(), Some(url));
        assert!(!draft.is_editable());
    }

    #[test]
    fn conflicting_submission_is_rejected() {
        let mut draft = Draft::new(PostEditorState::default());

        let original = "https://github.com/example/site/pull/42";

        draft.record_submission(original.to_string()).unwrap();

        assert!(
            draft.record_submission(
                "https://github.com/example/site/pull/43".to_string(),
            ).is_err()
        );

        assert_eq!(
            draft.submitted_pull_request(),
            Some(original),
        );
    }

    #[test]
    fn empty_submission_is_rejected() {
        let mut draft = Draft::new(PostEditorState::default());

        assert!(draft.record_submission(String::new()).is_err());
        assert!(draft.is_editable());
    }
}
