use std::sync::LazyLock;

use scraper::{ElementRef, Html, Selector};

use crate::html_link::HtmlLink;

const FOCUSABLE_TAGS: [&str; 5] = ["a", "button", "input", "select", "textarea"];

static HTML: LazyLock<Selector> = LazyLock::new(|| selector("html"));
static TITLE: LazyLock<Selector> = LazyLock::new(|| selector("title"));
static HEADINGS: LazyLock<Selector> = LazyLock::new(|| selector("h1, h2, h3, h4, h5, h6"));
static ANCHORS: LazyLock<Selector> = LazyLock::new(|| selector("a"));
static BUTTONS: LazyLock<Selector> = LazyLock::new(|| selector("button"));
static IMAGES: LazyLock<Selector> = LazyLock::new(|| selector("img"));
static METAS: LazyLock<Selector> = LazyLock::new(|| selector("meta"));
static LINKS: LazyLock<Selector> = LazyLock::new(|| selector("link"));
static ARIA_LABELLED: LazyLock<Selector> = LazyLock::new(|| selector("[aria-label]"));
static ARIA_HIDDEN: LazyLock<Selector> = LazyLock::new(|| selector("[aria-hidden]"));

fn selector(css: &str) -> Selector {
    Selector::parse(css).expect("static CSS selectors are valid")
}

/// An HTML document parsed once; the checks read facts from it instead of
/// re-scanning the raw text.
#[derive(Debug)]
pub(crate) struct HtmlPage {
    pub(crate) lang: String,
    pub(crate) title: String,
    heading_levels: Vec<u8>,
    pub(crate) anchors: Vec<HtmlLink>,
    pub(crate) buttons: Vec<HtmlLink>,
    pub(crate) images_without_alt: Vec<String>,
    pub(crate) empty_aria_labels: Vec<String>,
    pub(crate) focusable_hidden_elements: Vec<String>,
    pub(crate) canonical: String,
    metas: Vec<(String, String)>,
}

impl HtmlPage {
    pub(crate) fn parse(html: &str) -> Self {
        let document = Html::parse_document(html);

        let lang = document
            .select(&HTML)
            .next()
            .map(|element| attribute(&element, "lang"))
            .unwrap_or_default();
        let title = document
            .select(&TITLE)
            .next()
            .map(|element| element.text().collect::<String>().trim().to_string())
            .unwrap_or_default();
        let heading_levels = document
            .select(&HEADINGS)
            .filter_map(|element| element.value().name().strip_prefix('h')?.parse().ok())
            .collect();
        let metas = document
            .select(&METAS)
            .map(|element| {
                (
                    attribute(&element, "name").to_lowercase(),
                    attribute(&element, "content"),
                )
            })
            .collect();
        let canonical = document
            .select(&LINKS)
            .find(|element| attribute(element, "rel").eq_ignore_ascii_case("canonical"))
            .map(|element| attribute(&element, "href"))
            .unwrap_or_default();

        Self {
            lang,
            title,
            heading_levels,
            anchors: document
                .select(&ANCHORS)
                .map(|element| link(&element))
                .collect(),
            buttons: document
                .select(&BUTTONS)
                .map(|element| link(&element))
                .collect(),
            images_without_alt: document
                .select(&IMAGES)
                .filter(|element| element.value().attr("alt").is_none())
                .map(|element| start_tag(&element))
                .collect(),
            empty_aria_labels: document
                .select(&ARIA_LABELLED)
                .filter(|element| attribute(element, "aria-label").is_empty())
                .map(|element| start_tag(&element))
                .collect(),
            focusable_hidden_elements: document
                .select(&ARIA_HIDDEN)
                .filter(|element| {
                    attribute(element, "aria-hidden") == "true" && is_focusable(element)
                })
                .map(|element| start_tag(&element))
                .collect(),
            canonical,
            metas,
        }
    }

    pub(crate) fn meta_content(&self, name: &str) -> &str {
        self.metas
            .iter()
            .find(|(meta_name, _)| meta_name.eq_ignore_ascii_case(name))
            .map_or("", |(_, content)| content.as_str())
    }

    pub(crate) fn h1_count(&self) -> usize {
        self.heading_levels
            .iter()
            .filter(|level| **level == 1)
            .count()
    }
}

fn attribute(element: &ElementRef, name: &str) -> String {
    element
        .value()
        .attr(name)
        .unwrap_or_default()
        .trim()
        .to_string()
}

fn link(element: &ElementRef) -> HtmlLink {
    let has_name =
        !attribute(element, "aria-label").is_empty() || !attribute(element, "title").is_empty();
    let has_text = !element.text().collect::<String>().trim().is_empty();

    HtmlLink {
        start_tag: start_tag(element),
        href: element
            .value()
            .attr("href")
            .map(|href| href.trim().to_string()),
        has_accessible_text: has_name || has_text,
    }
}

fn is_focusable(element: &ElementRef) -> bool {
    FOCUSABLE_TAGS.contains(&element.value().name()) || attribute(element, "tabindex") == "0"
}

fn start_tag(element: &ElementRef) -> String {
    let value = element.value();
    let attributes: String = value
        .attrs()
        .map(|(name, content)| format!(" {name}=\"{content}\""))
        .collect();

    format!("<{}{attributes}>", value.name())
}
