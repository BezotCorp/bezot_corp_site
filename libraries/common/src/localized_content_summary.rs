use std::fmt;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalizedContentSummary {
    locale: String,
    status: String,
    title: String,
    slug: String,
    updated_at: Option<String>,
    block_count: usize,
}

impl LocalizedContentSummary {
    pub fn new(
        locale: String,
        status: String,
        title: String,
        slug: String,
        updated_at: Option<String>,
        block_count: usize,
    ) -> Self {
        Self {
            locale,
            status,
            title,
            slug,
            updated_at,
            block_count,
        }
    }

    pub fn locale(&self) -> &str {
        &self.locale
    }

    pub fn status(&self) -> &str {
        &self.status
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn slug(&self) -> &str {
        &self.slug
    }

    pub fn block_count(&self) -> usize {
        self.block_count
    }

    /// `query` is expected in lowercase.
    pub(crate) fn matches(&self, query: &str) -> bool {
        [&self.locale, &self.status, &self.title, &self.slug]
            .iter()
            .any(|value| value.to_lowercase().contains(query))
    }
}

impl fmt::Display for LocalizedContentSummary {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{} [{}] {} /{} blocks:{}",
            self.locale,
            self.status,
            self.title,
            self.slug.trim_start_matches('/'),
            self.block_count
        )
    }
}
