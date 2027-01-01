use serde_json::{Map, Value, json};

use crate::{
    rendered_route::{RenderedRoute, RouteKind},
    site_context::{SiteContext, text},
    site_urls::href_lang,
};

/// schema.org JSON-LD documents attached to each page.
pub(crate) struct StructuredData<'a> {
    context: &'a SiteContext<'a>,
}

impl<'a> StructuredData<'a> {
    pub(crate) fn new(context: &'a SiteContext<'a>) -> Self {
        Self { context }
    }

    pub(crate) fn for_route(&self, route: &RenderedRoute) -> Vec<Value> {
        let mut documents = vec![self.organization(), self.website()];

        let entry = match (&route.kind, &route.entry_id) {
            (RouteKind::Page, Some(entry_id)) => self.context.entry(entry_id),
            _ => None,
        };
        let Some(entry) = entry else {
            return documents;
        };
        let is_post = self.context.is_post(text(entry, "id"));

        if let Some(breadcrumb) = self.breadcrumb(entry, route) {
            documents.push(breadcrumb);
        }

        if is_post {
            documents.push(self.article(entry, route));
        } else if let Some(software) = self.software(entry, route) {
            documents.push(software);
        }

        documents
    }

    fn base(&self) -> &str {
        self.context.urls().base_text()
    }

    fn organization(&self) -> Value {
        let urls = self.context.urls();

        json!({
            "@context": "https://schema.org",
            "@type": "Organization",
            "@id": format!("{}/#organization", self.base()),
            "name": self.context.site_name(),
            "url": self.base(),
            "logo": urls.asset(urls.default_og_image()),
        })
    }

    fn website(&self) -> Value {
        let languages: Vec<String> = self.context.locales().into_iter().map(href_lang).collect();

        json!({
            "@context": "https://schema.org",
            "@type": "WebSite",
            "@id": format!("{}/#website", self.base()),
            "name": self.context.site_name(),
            "url": self.base(),
            "publisher": { "@id": format!("{}/#organization", self.base()) },
            "inLanguage": languages,
        })
    }

    fn breadcrumb(&self, entry: &Value, route: &RenderedRoute) -> Option<Value> {
        let urls = self.context.urls();
        let locale = route.locale.as_str();
        let localized = &entry["locales"][locale];
        let slug = text(localized, "slug");

        let mut items = vec![json!({
            "@type": "ListItem",
            "position": 1,
            "name": self.context.localized_text(locale, "homeLabel"),
            "item": urls.route(&format!("/{locale}/")),
        })];

        if let Some(blog_page) = self.context.blog_page(locale) {
            let blog_slug = text(&blog_page["locales"][locale], "slug");
            let in_blog = !blog_slug.is_empty()
                && slug != blog_slug
                && slug.starts_with(&format!("{blog_slug}/"));

            if in_blog {
                items.push(json!({
                    "@type": "ListItem",
                    "position": 2,
                    "name": "Blog",
                    "item": self.context.entry_url(blog_page, locale),
                }));
            }
        }

        items.push(json!({
            "@type": "ListItem",
            "position": items.len() + 1,
            "name": route.seo.og_title,
            "item": urls.route(&route.path),
        }));

        Some(json!({
            "@context": "https://schema.org",
            "@type": "BreadcrumbList",
            "itemListElement": items,
        }))
    }

    fn article(&self, entry: &Value, route: &RenderedRoute) -> Value {
        let urls = self.context.urls();
        let localized = &entry["locales"][route.locale.as_str()];
        let image = route
            .seo
            .og_image
            .as_deref()
            .filter(|image| !image.is_empty())
            .or_else(|| {
                localized["seo"]["ogImage"]
                    .as_str()
                    .filter(|image| !image.is_empty())
            })
            .unwrap_or_else(|| urls.default_og_image());
        let route_url = urls.route(&route.path);
        let published = entry.get("publishedAt").and_then(Value::as_str);
        let modified = entry.get("updatedAt").and_then(Value::as_str).or(published);

        let mut article = Map::new();
        article.insert("@context".into(), json!("https://schema.org"));
        article.insert("@type".into(), json!("Article"));
        article.insert("@id".into(), json!(format!("{route_url}#article")));
        article.insert("headline".into(), json!(route.seo.og_title));
        article.insert(
            "description".into(),
            json!(
                route
                    .seo
                    .og_description
                    .as_ref()
                    .or(route.seo.description.as_ref())
            ),
        );
        article.insert("image".into(), json!(urls.asset(image)));
        article.insert("datePublished".into(), json!(published));
        article.insert("dateModified".into(), json!(modified));
        article.insert(
            "author".into(),
            json!({
                "@type": "Organization",
                "name": entry.get("author").and_then(Value::as_str).unwrap_or(self.context.site_name()),
                "url": self.base(),
            }),
        );
        article.insert(
            "publisher".into(),
            json!({ "@id": format!("{}/#organization", self.base()) }),
        );
        article.insert(
            "mainEntityOfPage".into(),
            json!({ "@type": "WebPage", "@id": route_url }),
        );
        article.insert("inLanguage".into(), json!(href_lang(&route.locale)));

        without_nulls(article)
    }

    fn software(&self, entry: &Value, route: &RenderedRoute) -> Option<Value> {
        let blocks = entry["locales"][route.locale.as_str()]["blocks"].as_array()?;
        let release = blocks
            .iter()
            .find(|block| text(block, "type") == "tool_release")?;
        let tool_id = text(&release["props"], "tool");
        let tool = self.context.tool(tool_id)?;
        let hero = blocks.iter().find(|block| text(block, "type") == "hero");
        let route_url = self.context.urls().route(&route.path);
        let latest = tool["changelog"].get(0);

        let mut software = Map::new();
        software.insert("@context".into(), json!("https://schema.org"));
        software.insert("@type".into(), json!("SoftwareApplication"));
        software.insert("@id".into(), json!(format!("{route_url}#software")));
        software.insert(
            "name".into(),
            json!(
                hero.and_then(|hero| hero["props"]["title"].as_str())
                    .unwrap_or(tool_id)
            ),
        );
        software.insert("description".into(), json!(route.seo.description));
        software.insert("applicationCategory".into(), json!("DeveloperApplication"));
        software.insert("softwareVersion".into(), tool["version"].clone());

        if let Some(latest) = latest.filter(|latest| latest["version"] == tool["version"]) {
            software.insert("datePublished".into(), latest["date"].clone());
        }

        software.insert("url".into(), json!(route_url));

        if let Some(download) = release["props"]["linkUrl"]
            .as_str()
            .filter(|url| !url.is_empty())
        {
            software.insert("downloadUrl".into(), json!(download));
        }

        software.insert(
            "sameAs".into(),
            json!([format!("https://github.com/{}", text(tool, "repository"))]),
        );
        software.insert(
            "author".into(),
            json!({ "@id": format!("{}/#organization", self.base()) }),
        );
        software.insert(
            "publisher".into(),
            json!({ "@id": format!("{}/#organization", self.base()) }),
        );
        software.insert("inLanguage".into(), json!(href_lang(&route.locale)));

        Some(without_nulls(software))
    }
}

fn without_nulls(mut document: Map<String, Value>) -> Value {
    document.retain(|_, value| !value.is_null());
    Value::Object(document)
}
