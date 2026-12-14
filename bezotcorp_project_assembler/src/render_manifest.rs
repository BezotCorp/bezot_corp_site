use std::{collections::BTreeSet, io};

use bezotcorp_site_common::invalid_data;

use crate::rendered_route::RenderedRoute;

/// Output of the React render engine: the only thing the Rust finalization
/// needs from React. Routing, publication and SEO decisions are made once, by
/// the site runtime, and merely consumed here.
#[derive(Debug)]
pub(crate) struct RenderManifest {
    pub(crate) routes: Vec<RenderedRoute>,
    pub(crate) not_found: RenderedRoute,
}

impl RenderManifest {
    pub(crate) fn new(routes: Vec<RenderedRoute>, not_found: RenderedRoute) -> io::Result<Self> {
        let manifest = Self { routes, not_found };

        manifest.validate_unique_routes()?;
        manifest.validate_statuses()?;

        Ok(manifest)
    }

    /// Two results for the same route would silently overwrite each other's
    /// document. `/a` and `/a/` are the same route: they share a document.
    fn validate_unique_routes(&self) -> io::Result<()> {
        let mut seen = BTreeSet::new();

        for route in self.routes.iter().chain([&self.not_found]) {
            if !seen.insert(route.path.trim_matches('/')) {
                return Err(invalid_data(format!(
                    "route \"{}\" was rendered more than once",
                    route.path
                )));
            }
        }

        Ok(())
    }

    /// Published routes must render as 200 and the error page as a 404: a
    /// route that renders otherwise would ship a broken page.
    fn validate_statuses(&self) -> io::Result<()> {
        if let Some(route) = self.routes.iter().find(|route| route.status != 200) {
            return Err(invalid_data(format!(
                "route \"{}\" rendered with status {} instead of 200",
                route.path, route.status
            )));
        }

        if self.not_found.status != 404 {
            return Err(invalid_data(format!(
                "the 404 page rendered with status {} instead of 404",
                self.not_found.status
            )));
        }

        Ok(())
    }
}
