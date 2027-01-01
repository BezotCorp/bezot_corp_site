use std::{io, path::Path};

use crate::{node_render_session::NodeRenderSession, render_manifest::RenderManifest};

const SERVER_ENTRY: &str = "dist/server/entry-server.js";
const NOT_FOUND_ROUTE: &str = "/404";

/// Renders the compiled site with React. Node.js only runs the site's own
/// components; the assembler decides everything else: the routes to render,
/// their order, the error page and what a failed render means.
pub(crate) struct RenderEngine;

impl RenderEngine {
    /// Renders every prerendered route plus the error page in one Node.js
    /// process, which is stopped whatever the outcome.
    pub(crate) fn render(prebuild_root: &Path) -> io::Result<RenderManifest> {
        let server_entry = prebuild_root.join(SERVER_ENTRY);

        if !bezotcorp_site_filesystem::PathOperations::is_file(&server_entry) {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("the server bundle {} was not built", server_entry.display()),
            ));
        }

        let mut session = NodeRenderSession::start(prebuild_root, &server_entry)?;
        let paths = session.prerender_paths()?;
        let routes = paths
            .iter()
            .map(|path| session.render(path))
            .collect::<io::Result<Vec<_>>>()?;
        let not_found = session.render(NOT_FOUND_ROUTE)?;

        session.finish()?;

        RenderManifest::new(routes, not_found)
    }
}
