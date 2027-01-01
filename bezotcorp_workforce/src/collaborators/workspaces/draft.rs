use std::{collections::BTreeSet, io};

use serde::{Deserialize, Serialize};

use bezotcorp_site_common::{Locale, PostEditorState};

#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct Draft {
    article: PostEditorState,
    scope: BTreeSet<String>,
    scheduled_date: Option<String>,
    submitted_pull_request: Option<String>,
    abandoned: bool,
}

impl Draft {
    pub(crate) fn new(article: PostEditorState, scope: &BTreeSet<String>) -> Self {
        Self {
            article,
            scope: scope.clone(),
            scheduled_date: None,
            submitted_pull_request: None,
            abandoned: false,
        }
    }

    pub(crate) fn summary(&self) -> serde_json::Value {
        serde_json::json!({
            "id": self.article.id(),
            "title": self.article.locale(Locale::French).title(),
            "scheduled_date": self.scheduled_date,
            "submitted_pull_request": self.submitted_pull_request,
            "abandoned": self.abandoned,
        })
    }

    pub(crate) fn validate(&self) -> io::Result<()> {
        if self.scope.is_empty()
            || self.id().trim().is_empty()
            || (self.abandoned
                && (self.submitted_pull_request.is_some() || self.scheduled_date.is_some()))
            || self
                .submitted_pull_request
                .as_ref()
                .is_some_and(|url| url.trim().is_empty())
        {
            return Err(bezotcorp_site_common::invalid_data(
                "Invalid editorial draft state",
            ));
        }
        if let Some(date) = &self.scheduled_date {
            bezotcorp_site_common::CalendarDate::parse(date)?;
        }
        Ok(())
    }

    pub(crate) fn id(&self) -> &str {
        self.article.id()
    }

    pub(crate) fn scope(&self) -> &BTreeSet<String> {
        &self.scope
    }

    pub(crate) fn visible(&self, scope: &BTreeSet<String>) -> bool {
        self.scope.is_subset(scope)
    }

    pub(crate) fn article(&self) -> &PostEditorState {
        &self.article
    }

    pub(crate) fn require_submittable(&self, today: &str) -> io::Result<()> {
        self.require_editable()?;

        if self
            .scheduled_date
            .as_deref()
            .is_some_and(|date| date > today)
        {
            return Err(io::Error::other("Draft is scheduled for a future date"));
        }

        Ok(())
    }

    pub(crate) fn submitted_pull_request(&self) -> Option<&str> {
        self.submitted_pull_request.as_deref()
    }

    pub(crate) fn is_editable(&self) -> bool {
        !self.abandoned && self.submitted_pull_request.is_none()
    }

    pub(crate) fn revise(
        &mut self,
        mut article: PostEditorState,
        scope: &BTreeSet<String>,
    ) -> io::Result<()> {
        self.require_editable()?;

        article.continue_from(&self.article);
        article.mark_draft();

        self.article = article;
        self.scope.extend(scope.iter().cloned());

        Ok(())
    }

    pub(crate) fn schedule(&mut self, date: String, scope: &BTreeSet<String>) -> io::Result<()> {
        self.require_editable()?;
        self.scope.extend(scope.iter().cloned());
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

    pub(crate) fn record_submission(&mut self, pull_request: String) -> io::Result<()> {
        if pull_request.trim().is_empty() {
            return Err(io::Error::other("Missing editorial pull request URL"));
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
            return Err(io::Error::other("Draft is no longer editable"));
        }

        Ok(())
    }
}
