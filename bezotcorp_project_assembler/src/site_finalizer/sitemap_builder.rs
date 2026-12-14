use serde_json::Value;

use crate::{
    rendered_route::RenderedRoute,
    site_context::{SiteContext, text},
    site_urls::href_lang,
    text_escaping::escape_xml,
};

pub(crate) struct SitemapBuilder<'a> {
    context: &'a SiteContext<'a>,
}

impl<'a> SitemapBuilder<'a> {
    pub(crate) fn new(context: &'a SiteContext<'a>) -> Self {
        Self { context }
    }

    pub(crate) fn build(&self, routes: &[RenderedRoute]) -> String {
        let entries = routes
            .iter()
            .map(|route| self.url_entry(route))
            .collect::<Vec<_>>()
            .join("\n");

        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\" xmlns:xhtml=\"http://www.w3.org/1999/xhtml\">\n\
{entries}\n\
</urlset>\n"
        )
    }

    fn url_entry(&self, route: &RenderedRoute) -> String {
        let urls = self.context.urls();
        let mut links: Vec<String> = route
            .seo
            .alternates
            .iter()
            .map(|alternate| {
                format!(
                    "    <xhtml:link rel=\"alternate\" hreflang=\"{}\" href=\"{}\" />",
                    href_lang(&alternate.locale),
                    escape_xml(&urls.route(&alternate.path))
                )
            })
            .collect();
        links.push(format!(
            "    <xhtml:link rel=\"alternate\" hreflang=\"x-default\" href=\"{}\" />",
            escape_xml(&urls.route("/"))
        ));

        let last_modified = self
            .last_modified(route)
            .map(|date| format!("\n    <lastmod>{}</lastmod>", escape_xml(&date)))
            .unwrap_or_default();

        format!(
            "  <url>\n    <loc>{}</loc>{last_modified}\n{}\n  </url>",
            escape_xml(&urls.route(&route.path)),
            links.join("\n")
        )
    }

    fn last_modified(&self, route: &RenderedRoute) -> Option<String> {
        let entry: &Value = self.context.entry(route.entry_id.as_deref()?)?;
        let from_locale = text(&entry["locales"][route.locale.as_str()], "updatedAt");
        let date = if from_locale.is_empty() {
            text(entry, "updatedAt")
        } else {
            from_locale
        };

        Some(date.to_string()).filter(|date| !date.is_empty())
    }
}
