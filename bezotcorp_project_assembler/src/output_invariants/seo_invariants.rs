use serde::Deserialize;

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct SeoInvariants {
    pub(crate) require_title: bool,
    pub(crate) require_meta_description: bool,
    pub(crate) require_canonical: bool,
    pub(crate) require_canonical_matches_route: bool,
    pub(crate) require_html_lang: bool,
    pub(crate) require_single_h1: bool,
    pub(crate) forbid_noindex_on_published_pages: bool,
    pub(crate) exclude_files: Vec<String>,
}
