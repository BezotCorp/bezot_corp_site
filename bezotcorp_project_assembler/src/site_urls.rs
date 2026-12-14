use std::io;

use bezotcorp_site_common::invalid_data;
use url::Url;

/// Builds absolute URLs from the canonical host declared by the site.
#[derive(Debug)]
pub(crate) struct SiteUrls {
    base: Url,
    base_text: String,
    default_og_image: String,
}

impl SiteUrls {
    pub(crate) fn new(base_url: &str, default_og_image: &str) -> io::Result<Self> {
        let base = Url::parse(base_url).map_err(|error| {
            invalid_data(format!("website metadata baseUrl is invalid: {error}"))
        })?;

        Ok(Self {
            base,
            base_text: base_url.to_string(),
            default_og_image: default_og_image.to_string(),
        })
    }

    /// The base URL exactly as written in the site metadata.
    pub(crate) fn base_text(&self) -> &str {
        &self.base_text
    }

    pub(crate) fn default_og_image(&self) -> &str {
        &self.default_og_image
    }

    /// Absolute URL of a route (always with a trailing slash).
    pub(crate) fn route(&self, route_path: &str) -> String {
        self.join(&normalize_route_path(route_path))
    }

    /// Absolute URL of a file or an asset; an empty path means the default image.
    pub(crate) fn asset(&self, asset_path: &str) -> String {
        if asset_path.is_empty() {
            self.join(&self.default_og_image)
        } else {
            self.join(asset_path)
        }
    }

    pub(crate) fn file(&self, file_path: &str) -> String {
        self.join(file_path)
    }

    fn join(&self, target: &str) -> String {
        self.base
            .join(target)
            .map_or_else(|_| target.to_string(), |url| url.to_string())
    }
}

pub(crate) fn normalize_route_path(route_path: &str) -> String {
    if route_path.is_empty() || route_path == "/" {
        "/".to_string()
    } else if route_path.ends_with('/') {
        route_path.to_string()
    } else {
        format!("{route_path}/")
    }
}

/// `fr-fr` becomes `fr-FR`; any other form is kept as is.
pub(crate) fn href_lang(locale: &str) -> String {
    match locale.split_once('-') {
        Some((language, region))
            if language.len() == 2
                && region.len() == 2
                && locale.chars().all(|c| c.is_ascii_lowercase() || c == '-') =>
        {
            format!("{language}-{}", region.to_uppercase())
        }
        _ => locale.to_string(),
    }
}
