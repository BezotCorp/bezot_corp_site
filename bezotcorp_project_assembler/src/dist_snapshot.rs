use std::{collections::BTreeSet, io, path::Path};

use bezotcorp_site_filesystem::{Directory, EntryKind, open_file_location, File};
use regex::Regex;

use crate::{
    confined_directory::reject_symbolic_links, dist_html_page::DistHtmlPage,
    dist_text_file::DistTextFile, html_page::HtmlPage,
};

/// The production directory read exactly once: file list, public texts and
/// parsed HTML pages. Every output check works from this representation.
#[derive(Debug)]
pub(crate) struct DistSnapshot {
    pub(crate) exists: bool,
    files: BTreeSet<String>,
    pub(crate) text_files: Vec<DistTextFile>,
    pub(crate) html_pages: Vec<DistHtmlPage>,
    pub(crate) sitemap_locations: Vec<String>,
}

impl DistSnapshot {
    pub(crate) fn read(dist_dir: &Path) -> io::Result<Self> {
        let dist = open_dist(dist_dir)?;
        let exists = dist.is_some();
        let mut files = BTreeSet::new();
        let mut public_texts = Vec::new();

        if let Some(dist) = &dist {
            for path in dist.files(|_| true)? {
                let relative_path = path.as_ref().to_string_lossy().replace('\\', "/");

                if is_public_text(&relative_path) {
                    public_texts.push((relative_path.clone(), path));
                }

                files.insert(relative_path);
            }
        }

        let mut text_files = Vec::new();
        let mut html_pages = Vec::new();

        for (relative_path, path) in &public_texts {
            let Some(dist) = &dist else {
                break;
            };

            let text = File::read_string(dist, path)?;

            if relative_path.ends_with(".html") {
                html_pages.push(DistHtmlPage {
                    relative_path: relative_path.clone(),
                    route: DistHtmlPage::route_of(relative_path),
                    page: HtmlPage::parse(&text),
                });
            }

            text_files.push(DistTextFile {
                relative_path: relative_path.clone(),
                text,
            });
        }

        let sitemap_locations = text_files
            .iter()
            .find(|file| file.relative_path == "sitemap.xml")
            .map(|file| sitemap_locations(&file.text))
            .unwrap_or_default();

        Ok(Self {
            exists,
            files,
            text_files,
            html_pages,
            sitemap_locations,
        })
    }

    pub(crate) fn has_file(&self, relative_path: &str) -> bool {
        self.files.contains(relative_path)
    }

    /// True for a file, or for a directory containing at least one file.
    pub(crate) fn has_path(&self, relative_path: &str) -> bool {
        let directory = format!("{}/", relative_path.trim_end_matches('/'));

        self.has_file(relative_path) || self.files.iter().any(|file| file.starts_with(&directory))
    }
}

fn is_public_text(relative_path: &str) -> bool {
    let name = relative_path.rsplit('/').next().unwrap_or(relative_path);

    [".html", ".xml", ".txt"]
        .iter()
        .any(|extension| name.ends_with(extension))
        || name == ".htaccess"
}

fn sitemap_locations(sitemap: &str) -> Vec<String> {
    let pattern = Regex::new(r"<loc>([^<]+)</loc>").expect("static pattern is valid");

    pattern
        .captures_iter(sitemap)
        .map(|capture| capture[1].trim().to_string())
        .collect()
}

/// The production directory, or nothing when it does not exist. A symbolic
/// link in its place, or anywhere inside it, is an error.
fn open_dist(dist_dir: &Path) -> io::Result<Option<Directory>> {
    let (parent, name) = open_file_location(dist_dir)?;

    reject_symbolic_links(&parent, &name, "production output")?;

    if parent.entry_kind(&name)? == Some(EntryKind::Directory) {
        Ok(Some(parent.open_directory(&name)?))
    } else {
        Ok(None)
    }
}
