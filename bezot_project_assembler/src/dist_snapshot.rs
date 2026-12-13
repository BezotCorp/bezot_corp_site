use std::{collections::BTreeSet, fs, io, path::Path};

use regex::Regex;

use crate::{dist_html_page::DistHtmlPage, dist_text_file::DistTextFile, html_page::HtmlPage};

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
        let mut files = BTreeSet::new();
        let exists = dist_dir.is_dir();

        if exists {
            collect_files(dist_dir, dist_dir, &mut files)?;
        }

        let mut text_files = Vec::new();
        let mut html_pages = Vec::new();

        for relative_path in &files {
            if !is_public_text(relative_path) {
                continue;
            }

            let text = fs::read_to_string(dist_dir.join(relative_path))?;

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

fn collect_files(root: &Path, directory: &Path, files: &mut BTreeSet<String>) -> io::Result<()> {
    for entry in fs::read_dir(directory)? {
        let path = entry?.path();

        if path.is_dir() {
            collect_files(root, &path, files)?;
        } else if let Ok(relative) = path.strip_prefix(root) {
            files.insert(relative.to_string_lossy().replace('\\', "/"));
        }
    }

    Ok(())
}
