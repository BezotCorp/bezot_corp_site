/// A link or a button of an HTML page, reduced to what the checks need.
#[derive(Debug, Clone)]
pub(crate) struct HtmlLink {
    /// The element's start tag, for error messages.
    pub(crate) start_tag: String,
    pub(crate) href: Option<String>,
    pub(crate) has_accessible_text: bool,
}
