use std::io;

use bezotcorp_site_common::invalid_data;
use regex::Regex;

use crate::{
    rendered_route::RenderedRoute,
    site_context::SiteContext,
    site_finalizer::structured_data::StructuredData,
    site_urls::href_lang,
    text_escaping::{escape_html, json_for_html},
};

/// Turns a rendered route into the final HTML document: injects the React
/// markup and the metadata into the Vite-built HTML template.
pub(crate) struct DocumentRenderer<'a> {
    context: &'a SiteContext<'a>,
    structured_data: StructuredData<'a>,
    template: String,
    html_tag: Regex,
    title_tag: Regex,
}

impl<'a> DocumentRenderer<'a> {
    pub(crate) fn new(context: &'a SiteContext<'a>, template: String) -> io::Result<Self> {
        for marker in ["<div id=\"root\"></div>", "</head>"] {
            if !template.contains(marker) {
                return Err(invalid_data(format!(
                    "the HTML template does not contain the expected marker {marker}"
                )));
            }
        }

        Ok(Self {
            context,
            structured_data: StructuredData::new(context),
            template,
            html_tag: Regex::new(r#"<html lang="[^"]*">"#).map_err(invalid_data)?,
            title_tag: Regex::new(r"(?s)<title>.*?</title>").map_err(invalid_data)?,
        })
    }

    pub(crate) fn render(&self, route: &RenderedRoute) -> String {
        let seo = &route.seo;
        let html_tag = format!("<html lang=\"{}\">", escape_html(&seo.lang));
        let title_tag = format!("<title>{}</title>", escape_html(&seo.title));
        let root = format!("<div id=\"root\">{}</div>", route.app_html);
        let head = format!("{}\n  </head>", self.head_tags(route));

        let document = self
            .html_tag
            .replace(&self.template, regex::NoExpand(&html_tag));
        let document = self
            .title_tag
            .replace(&document, regex::NoExpand(&title_tag));

        document
            .replacen("<div id=\"root\"></div>", &root, 1)
            .replacen("</head>", &head, 1)
    }

    /// Content used to detect publication changes independently
    /// of generated JavaScript and CSS bundle names.
    pub(crate) fn publication_content(
        &self,
        route: &RenderedRoute,
    ) -> Vec<u8> {
        let mut content = Vec::new();

        for part in [
            route.seo.lang.as_str(),
            route.seo.title.as_str(),
            route.app_html.as_str(),
            self.head_tags(route).as_str(),
        ] {
            content.extend_from_slice(
                &(part.len() as u64).to_be_bytes(),
            );
            content.extend_from_slice(part.as_bytes());
        }

        content
    }

    fn head_tags(&self, route: &RenderedRoute) -> String {
        let urls = self.context.urls();
        let seo = &route.seo;
        let description = seo.description.as_deref().unwrap_or_default();
        let og_description = seo
            .og_description
            .as_deref()
            .filter(|text| !text.is_empty())
            .or(Some(description).filter(|text| !text.is_empty()));
        let og_image = seo.og_image.as_deref().filter(|image| !image.is_empty());
        let is_article = route
            .entry_id
            .as_deref()
            .is_some_and(|entry_id| self.context.is_post(entry_id));

        let mut tags = vec![
            format!(
                r#"<meta name="description" content="{}">"#,
                escape_html(description)
            ),
            format!(
                r#"<meta name="robots" content="{}">"#,
                escape_html(&seo.robots)
            ),
            format!(
                r#"<link rel="alternate" type="application/rss+xml" title="{} RSS" href="{}">"#,
                escape_html(self.context.site_name()),
                escape_html(&urls.file("/rss.xml"))
            ),
        ];

        if let Some(canonical_path) = seo
            .canonical_path
            .as_deref()
            .filter(|path| !path.is_empty())
        {
            let canonical = escape_html(&urls.route(canonical_path));
            tags.push(format!(r#"<link rel="canonical" href="{canonical}">"#));
            tags.push(format!(r#"<meta property="og:url" content="{canonical}">"#));
        }

        for alternate in &seo.alternates {
            tags.push(format!(
                r#"<link rel="alternate" hreflang="{}" href="{}">"#,
                href_lang(&alternate.locale),
                escape_html(&urls.route(&alternate.path))
            ));
        }

        tags.push(format!(
            r#"<link rel="alternate" hreflang="x-default" href="{}">"#,
            escape_html(&urls.route("/"))
        ));
        tags.push(format!(
            r#"<meta property="og:title" content="{}">"#,
            escape_html(&seo.og_title)
        ));

        if let Some(text) = og_description {
            tags.push(format!(
                r#"<meta property="og:description" content="{}">"#,
                escape_html(text)
            ));
        }

        tags.push(format!(
            r#"<meta property="og:type" content="{}">"#,
            if is_article { "article" } else { "website" }
        ));

        if let Some(image) = og_image {
            tags.push(format!(
                r#"<meta property="og:image" content="{}">"#,
                escape_html(&urls.asset(image))
            ));
        }

        tags.push(r#"<meta name="twitter:card" content="summary_large_image">"#.to_string());
        tags.push(format!(
            r#"<meta name="twitter:title" content="{}">"#,
            escape_html(&seo.og_title)
        ));

        if let Some(text) = og_description {
            tags.push(format!(
                r#"<meta name="twitter:description" content="{}">"#,
                escape_html(text)
            ));
        }

        if let Some(image) = og_image {
            tags.push(format!(
                r#"<meta name="twitter:image" content="{}">"#,
                escape_html(&urls.asset(image))
            ));
        }

        let html_tags = tags
            .iter()
            .map(|tag| format!("    {tag}"))
            .collect::<Vec<_>>()
            .join("\n");
        let json_ld = self
            .structured_data
            .for_route(route)
            .iter()
            .map(|document| {
                format!(
                    r#"    <script type="application/ld+json">{}</script>"#,
                    json_for_html(document)
                )
            })
            .collect::<Vec<_>>()
            .join("\n");

        format!("{html_tags}\n{json_ld}")
    }
}
