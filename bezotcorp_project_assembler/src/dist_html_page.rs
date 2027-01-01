use crate::html_page::HtmlPage;

/// An HTML file of the production output, parsed once.
#[derive(Debug)]
pub(crate) struct DistHtmlPage {
    /// Path relative to the production directory, with `/` separators.
    pub(crate) relative_path: String,
    /// The public route it serves (`/fr-fr/`), absent for non-index files.
    pub(crate) route: Option<String>,
    pub(crate) page: HtmlPage,
}

impl DistHtmlPage {
    pub(crate) fn route_of(relative_path: &str) -> Option<String> {
        if relative_path == "index.html" {
            Some("/".to_string())
        } else {
            relative_path
                .strip_suffix("index.html")
                .filter(|prefix| prefix.ends_with('/'))
                .map(|prefix| format!("/{prefix}"))
        }
    }
}
