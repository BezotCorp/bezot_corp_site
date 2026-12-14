use bezotcorp_site_filesystem::File;
mod document_renderer;
mod finalized_files;
mod rewrite_rules_builder;
mod rss_builder;
mod sitemap_builder;
mod structured_data;

use std::{
    io,
    path::{Component, Path, PathBuf},
};

use bezotcorp_site_common::invalid_data;
use bezotcorp_site_filesystem::RelativePath;

use crate::{
    publication_files::PublicationFiles,
    publication_state::PublicationState,
};
use time::OffsetDateTime;

use crate::{
    confined_directory::open_directory_rejecting_links, content_reader::ContentModel,
    render_manifest::RenderManifest, rendered_route::RenderedRoute, site_context::SiteContext,
};
use document_renderer::DocumentRenderer;
use finalized_files::FinalizedFiles;
use rewrite_rules_builder::RewriteRulesBuilder;
use rss_builder::RssBuilder;
use sitemap_builder::SitemapBuilder;

/// Turns the output of the React render engine into the production files of
/// the site. Nothing here needs React: documents, metadata, structured data,
/// sitemap, feeds, robots, rewrite rules and error pages.
pub(crate) struct SiteFinalizer;

impl SiteFinalizer {
    /// Writes the production files into `dist_dir` and returns the number of
    /// rendered routes. Nothing is written unless every file is valid.
    pub(crate) fn finalize(
        dist_dir: &Path,
        manifest: &RenderManifest,
        content: &ContentModel,
        publication_files: Option<&PublicationFiles>,
    ) -> io::Result<(usize, Option<PublicationState>)> {
        let context = SiteContext::new(content)?;
        let dist = open_directory_rejecting_links(dist_dir, "production output")?;
        let template = File::read_string(&dist, &RelativePath::new("index.html")?)?;
        let renderer = DocumentRenderer::new(&context, template)?;
        let mut files = FinalizedFiles::new();
        let today = OffsetDateTime::now_utc().date();
        let site = context.urls().base_text();

        let previous = publication_files
            .map(PublicationFiles::read)
            .transpose()?;

        if let Some(previous) = &previous {
            previous.validate(site, today)?;
        }

        let mut publication = previous
            .as_ref()
            .map(|_| PublicationState::new(site));

        for route in &manifest.routes {
            if let (Some(previous), Some(publication)) =
                (&previous, &mut publication)
            {
                publication.register(
                    previous,
                    context.urls().route(&route.path),
                    &renderer.publication_content(route),
                    today,
                )?;
            }

            files.add(route_document_path(route)?, renderer.render(route))?;
        }

        files.add(
            PathBuf::from("404.html"),
            renderer.render(&manifest.not_found),
        )?;
        files.add(
            PathBuf::from("sitemap.xml"),
            SitemapBuilder::new(&context)
                .build(&manifest.routes, publication.as_ref()),
        )?;

        let feed =
            RssBuilder::new(&context, OffsetDateTime::now_utc()).build(context.default_locale())?;
        files.add(PathBuf::from("rss.xml"), feed.clone())?;
        files.add(PathBuf::from("feed.xml"), feed)?;
        files.add(
            PathBuf::from("robots.txt"),
            format!(
                "User-agent: *\nAllow: /\n\nSitemap: {}\n",
                context.urls().file("/sitemap.xml")
            ),
        )?;
        files.add(
            PathBuf::from(".htaccess"),
            RewriteRulesBuilder::new(&context).build(&manifest.routes),
        )?;

        files.write_into(&dist)?;

        Ok((manifest.routes.len(), publication))
    }
}

/// The document of a route: `/a/b/` becomes `a/b/index.html`. A route path is
/// absolute and made of plain, non-empty segments; anything else could be
/// written outside the production directory.
fn route_document_path(route: &RenderedRoute) -> io::Result<PathBuf> {
    let invalid = || {
        invalid_data(format!(
            "route \"{}\" is not a valid path inside the production directory",
            route.path
        ))
    };
    let relative = route.path.strip_prefix('/').ok_or_else(invalid)?;
    let relative = relative.strip_suffix('/').unwrap_or(relative);
    let mut document = PathBuf::new();

    if !relative.is_empty() {
        for segment in relative.split('/') {
            let is_plain_name = !segment.is_empty()
                && !segment.contains(['\\', '\0'])
                && matches!(
                    Path::new(segment)
                        .components()
                        .collect::<Vec<_>>()
                        .as_slice(),
                    [Component::Normal(_)]
                );

            if !is_plain_name {
                return Err(invalid());
            }

            document.push(segment);
        }
    }

    document.push("index.html");

    Ok(document)
}
