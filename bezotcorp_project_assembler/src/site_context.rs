use std::io;

use serde_json::Value;

use crate::{content_reader::ContentModel, site_urls::SiteUrls};

/// Read-only view over the validated content used while finalizing the site.
#[derive(Debug)]
pub(crate) struct SiteContext<'a> {
    content: &'a ContentModel,
    urls: SiteUrls,
}

impl<'a> SiteContext<'a> {
    pub(crate) fn new(content: &'a ContentModel) -> io::Result<Self> {
        let urls = SiteUrls::new(
            text(&content.site, "baseUrl"),
            text(&content.site, "defaultOgImage"),
        )?;

        Ok(Self { content, urls })
    }

    pub(crate) fn urls(&self) -> &SiteUrls {
        &self.urls
    }

    pub(crate) fn site_name(&self) -> &str {
        text(&self.content.site, "name")
    }

    pub(crate) fn default_locale(&self) -> &str {
        text(&self.content.site, "defaultLocale")
    }

    pub(crate) fn locales(&self) -> Vec<&str> {
        self.content.site["locales"]
            .as_array()
            .map(|locales| locales.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default()
    }

    pub(crate) fn localized_text(&self, locale: &str, key: &str) -> &str {
        self.content.site["localizedTexts"][locale][key]
            .as_str()
            .unwrap_or_default()
    }

    pub(crate) fn redirects(&self) -> &[Value] {
        self.content.redirects.as_array().map_or(&[], Vec::as_slice)
    }

    pub(crate) fn gone_routes(&self) -> &[Value] {
        self.content.gone.as_array().map_or(&[], Vec::as_slice)
    }

    pub(crate) fn tool(&self, tool_id: &str) -> Option<&Value> {
        self.content.versions["tools"].get(tool_id)
    }

    pub(crate) fn posts(&self) -> &[Value] {
        &self.content.posts
    }

    pub(crate) fn entry(&self, entry_id: &str) -> Option<&Value> {
        self.content
            .pages
            .iter()
            .chain(&self.content.posts)
            .find(|entry| text(entry, "id") == entry_id)
    }

    pub(crate) fn is_post(&self, entry_id: &str) -> bool {
        self.content
            .posts
            .iter()
            .any(|post| text(post, "id") == entry_id)
    }

    /// The page listing the blog posts, as configured by the content index.
    pub(crate) fn blog_page(&self, locale: &str) -> Option<&Value> {
        self.content.pages.iter().find(|page| {
            text(page, "id") == self.content.blog_entry_page_id
                && page["locales"].get(locale).is_some()
        })
    }

    /// `/{locale}/{slug}` without trailing slash, as the site runtime writes it.
    fn entry_path(&self, entry: &Value, locale: &str) -> String {
        let slug = text(&entry["locales"][locale], "slug");

        if slug.is_empty() {
            format!("/{locale}")
        } else {
            format!("/{locale}/{slug}")
        }
    }

    pub(crate) fn entry_url(&self, entry: &Value, locale: &str) -> String {
        self.urls.route(&self.entry_path(entry, locale))
    }
}

pub(crate) fn text<'v>(value: &'v Value, key: &str) -> &'v str {
    value.get(key).and_then(Value::as_str).unwrap_or_default()
}
