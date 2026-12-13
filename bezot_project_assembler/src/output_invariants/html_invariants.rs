use serde::Deserialize;

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct HtmlInvariants {
    pub(crate) require_html_lang: bool,
    pub(crate) require_single_h1: bool,
    pub(crate) require_image_alt: bool,
    pub(crate) forbid_empty_aria_label: bool,
    pub(crate) forbid_focusable_aria_hidden: bool,
    pub(crate) require_internal_links_to_exist: bool,
    pub(crate) exclude_files: Vec<String>,
}
