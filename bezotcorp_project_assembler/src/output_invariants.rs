mod dist_invariants;
mod html_invariants;
mod seo_invariants;
mod sitemap_invariants;

use std::{io, path::Path};

use bezotcorp_site_common::invalid_data;
use bezotcorp_site_filesystem::{Directory, Error, RelativePath, Json};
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
        let path = RelativePath::new("content/site-output-invariants.json")?;

        Json::read(&Directory::open(project_root)?, &path)
            .map_err(|error| match error {
                Error::Deserialization(message) => invalid_data(format!(
                    "{} is invalid: {message}",
                    project_root.join(path.as_ref()).display()
                )),
                error => error.into(),
            })
    }
}
