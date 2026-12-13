use serde::Deserialize;

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct SitemapInvariants {
    pub(crate) require_loc_targets_to_exist_in_dist: bool,
    pub(crate) require_html_files_to_be_listed: bool,
    pub(crate) require_canonical_host: String,
    pub(crate) exclude_files: Vec<String>,
}
