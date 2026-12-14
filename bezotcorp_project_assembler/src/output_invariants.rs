mod dist_invariants;
mod html_invariants;
mod seo_invariants;
mod sitemap_invariants;

use std::{fs, io, path::Path};

use bezotcorp_site_common::invalid_data;
use serde::Deserialize;

use dist_invariants::DistInvariants;
use html_invariants::HtmlInvariants;
use seo_invariants::SeoInvariants;
use sitemap_invariants::SitemapInvariants;

/// What the consuming site requires of its production output, read from the
/// site's own `content/site-output-invariants.json`.
#[derive(Debug, Deserialize)]
pub(crate) struct OutputInvariants {
    pub(crate) dist: DistInvariants,
    pub(crate) sitemap: SitemapInvariants,
    pub(crate) seo: SeoInvariants,
    pub(crate) html: HtmlInvariants,
}

impl OutputInvariants {
    pub(crate) fn read(project_root: &Path) -> io::Result<Self> {
        let path = project_root.join("content/site-output-invariants.json");
        let text = fs::read_to_string(&path)?;

        serde_json::from_str(&text)
            .map_err(|error| invalid_data(format!("{} is invalid: {error}", path.display())))
    }
}
