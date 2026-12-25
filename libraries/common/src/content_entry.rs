use std::fmt;

use serde::{Deserialize, Serialize};

use crate::locales::FRENCH_LOCALE;
use crate::localized_content_summary::LocalizedContentSummary;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContentEntry {
    kind: String,
    id: String,
    status: String,
    locales: Vec<LocalizedContentSummary>,
}

impl ContentEntry {
    /// A page has no status of its own: it is published as soon as one of
    /// its locales is.
    pub fn page(id: String, locales: Vec<LocalizedContentSummary>) -> Self {
        let status = if locales.iter().any(|locale| locale.status() == "published") {
            "published".to_string()
        } else {
            locales
                .first()
                .map_or("unknown", LocalizedContentSummary::status)
                .to_string()
        };

        Self {
            kind: "page".to_string(),
            id,
            status,
            locales,
        }
    }

    pub fn post(id: String, status: String, locales: Vec<LocalizedContentSummary>) -> Self {
        Self {
            kind: "post".to_string(),
            id,
            status,
            locales,
        }
    }

    pub fn kind(&self) -> &str {
        &self.kind
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn status(&self) -> &str {
        &self.status
    }

    pub fn locales(&self) -> &[LocalizedContentSummary] {
        &self.locales
    }

    pub fn is_page(&self) -> bool {
        self.kind == "page"
    }

    pub fn is_post(&self) -> bool {
        self.kind == "post"
    }

    pub fn is_published(&self) -> bool {
        self.status == "published"
    }

    pub fn is_draft(&self) -> bool {
        self.status == "draft"
    }

    pub fn is_archived(&self) -> bool {
        self.status == "archived"
    }

    pub fn is_bilingual(&self) -> bool {
        self.locales.len() >= 2
    }

    /// The French locale when there is one, the first one otherwise.
    pub fn primary_locale(&self) -> Option<&LocalizedContentSummary> {
        self.locales
            .iter()
            .find(|locale| locale.locale() == FRENCH_LOCALE)
            .or_else(|| self.locales.first())
    }

    /// `query` is expected in lowercase.
    pub fn matches(&self, query: &str) -> bool {
        [&self.kind, &self.id, &self.status]
            .iter()
            .any(|value| value.to_lowercase().contains(query))
            || self.locales.iter().any(|locale| locale.matches(query))
    }
}

impl fmt::Display for ContentEntry {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} {}", self.kind, self.id)?;

        for locale in &self.locales {
            write!(formatter, "\n  {locale}")?;
        }

        Ok(())
    }
}
