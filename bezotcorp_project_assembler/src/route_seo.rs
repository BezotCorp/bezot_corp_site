use serde::Deserialize;

use crate::seo_alternate::SeoAlternate;

/// SEO metadata of a route, exactly as produced by the site runtime.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RouteSeo {
    pub(crate) title: String,
    #[serde(default)]
    pub(crate) description: Option<String>,
    pub(crate) robots: String,
    pub(crate) lang: String,
    #[serde(default)]
    pub(crate) canonical_path: Option<String>,
    #[serde(default)]
    pub(crate) alternates: Vec<SeoAlternate>,
    pub(crate) og_title: String,
    #[serde(default)]
    pub(crate) og_description: Option<String>,
    #[serde(default)]
    pub(crate) og_image: Option<String>,
}
