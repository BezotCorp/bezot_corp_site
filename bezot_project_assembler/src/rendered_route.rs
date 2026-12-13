use serde::Deserialize;

use crate::route_seo::RouteSeo;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum RouteKind {
    Root,
    Page,
    NotFound,
}

/// One route rendered by the React engine.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RenderedRoute {
    pub(crate) path: String,
    pub(crate) app_html: String,
    pub(crate) status: u16,
    pub(crate) kind: RouteKind,
    pub(crate) locale: String,
    /// Content entry (page or post) behind a `Page` route.
    #[serde(default)]
    pub(crate) entry_id: Option<String>,
    pub(crate) seo: RouteSeo,
}
