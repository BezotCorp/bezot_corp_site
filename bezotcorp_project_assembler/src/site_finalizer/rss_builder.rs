use std::io;

use bezotcorp_site_common::invalid_data;
use serde_json::Value;
use time::{Date, OffsetDateTime, format_description::FormatItem, macros::format_description};

use crate::{
    site_context::{SiteContext, text},
    site_urls::href_lang,
    text_escaping::escape_xml,
};

const HTTP_DATE: &[FormatItem<'static>] = format_description!(
    "[weekday repr:short], [day] [month repr:short] [year] [hour]:[minute]:[second] GMT"
);
const ISO_DATE: &[FormatItem<'static>] = format_description!("[year]-[month]-[day]");

pub(crate) struct RssBuilder<'a> {
    context: &'a SiteContext<'a>,
    now: OffsetDateTime,
}

impl<'a> RssBuilder<'a> {
    pub(crate) fn new(context: &'a SiteContext<'a>, now: OffsetDateTime) -> Self {
        Self { context, now }
    }

    pub(crate) fn build(&self, locale: &str) -> io::Result<String> {
        let urls = self.context.urls();
        let blog_url = self.context.blog_page(locale).map_or_else(
            || urls.route(&format!("/{locale}/blog/")),
            |page| self.context.entry_url(page, locale),
        );

        let items = self
            .published_posts(locale)
            .iter()
            .map(|post| self.item(post, locale))
            .collect::<io::Result<Vec<_>>>()?
            .join("\n");

        let header = [
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>".to_string(),
            "<rss version=\"2.0\" xmlns:content=\"http://purl.org/rss/1.0/modules/content/\">"
                .to_string(),
            "  <channel>".to_string(),
            format!(
                "    <title>{}</title>",
                escape_xml(self.context.site_name())
            ),
            format!("    <link>{}</link>", escape_xml(&blog_url)),
            format!(
                "    <description>{}</description>",
                escape_xml(self.context.localized_text(locale, "feedDescription"))
            ),
            format!(
                "    <language>{}</language>",
                escape_xml(&href_lang(locale))
            ),
            format!(
                "    <lastBuildDate>{}</lastBuildDate>",
                escape_xml(&format_http_date(self.now)?)
            ),
        ];

        Ok(format!(
            "{}\n{items}\n  </channel>\n</rss>\n",
            header.join("\n")
        ))
    }

    fn published_posts(&self, locale: &str) -> Vec<&Value> {
        let mut posts: Vec<&Value> = self
            .context
            .posts()
            .iter()
            .filter(|post| {
                text(post, "status") == "published" && post["locales"].get(locale).is_some()
            })
            .collect();

        posts.sort_by(|left, right| text(right, "publishedAt").cmp(text(left, "publishedAt")));
        posts
    }

    fn item(&self, post: &Value, locale: &str) -> io::Result<String> {
        let content = &post["locales"][locale];
        let url = self.context.entry_url(post, locale);
        let seo = &content["seo"];
        let description = seo["description"]
            .as_str()
            .or_else(|| seo["ogDescription"].as_str())
            .unwrap_or_default();
        let title = seo["ogTitle"]
            .as_str()
            .or_else(|| seo["title"].as_str())
            .unwrap_or_else(|| text(post, "id"));
        let published = parse_publication_date(text(post, "publishedAt"))?;
        let body = plain_text(content);

        let lines = [
            "    <item>".to_string(),
            format!("      <title>{}</title>", escape_xml(title)),
            format!("      <link>{}</link>", escape_xml(&url)),
            format!(
                "      <guid isPermaLink=\"true\">{}</guid>",
                escape_xml(&url)
            ),
            format!(
                "      <pubDate>{}</pubDate>",
                escape_xml(&format_http_date(published)?)
            ),
            format!(
                "      <description>{}</description>",
                escape_xml(description)
            ),
            format!(
                "      <content:encoded><![CDATA[{}]]></content:encoded>",
                body.replace("]]>", "]]]]><![CDATA[>")
            ),
            "    </item>".to_string(),
        ];

        Ok(lines.join("\n"))
    }
}

fn plain_text(content: &Value) -> String {
    content["blocks"]
        .as_array()
        .map(|blocks| {
            blocks
                .iter()
                .filter(|block| text(block, "type") == "paragraph")
                .filter_map(|block| block["props"]["text"].as_str())
                .collect::<Vec<_>>()
                .join("\n\n")
        })
        .unwrap_or_default()
}

fn parse_publication_date(value: &str) -> io::Result<OffsetDateTime> {
    Date::parse(value, ISO_DATE)
        .map(|date| date.midnight().assume_utc())
        .or_else(|_| OffsetDateTime::parse(value, &time::format_description::well_known::Rfc3339))
        .map_err(|_| invalid_data(format!("publishedAt \"{value}\" is not an ISO date")))
}

fn format_http_date(date: OffsetDateTime) -> io::Result<String> {
    date.to_offset(time::UtcOffset::UTC)
        .format(HTTP_DATE)
        .map_err(invalid_data)
}
