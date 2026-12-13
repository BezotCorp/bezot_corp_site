use serde::Deserialize;

/// One `hreflang` alternative of a rendered route.
#[derive(Debug, Clone, Deserialize)]
pub(crate) struct SeoAlternate {
    pub(crate) locale: String,
    pub(crate) path: String,
}
