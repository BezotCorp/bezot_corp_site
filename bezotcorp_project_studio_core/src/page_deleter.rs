use std::io;
use std::path::Path;

use bezotcorp_site_common::Locale;
use bezotcorp_site_common::{invalid_data, invalid_input};
use bezotcorp_site_filesystem::{Directory, Json, RelativePath};
use serde_json::Value;

use crate::gone_route_writer::record_gone_route;
use crate::page_reader::load_page_editor;

pub(crate) fn delete_page(project_root: &Path, page_id: &str) -> io::Result<()> {
    let project = Directory::open(project_root)?;
    reject_structural_page(&project, page_id)?;

    let editor = load_page_editor(project_root, page_id)?;
    let page_dir = RelativePath::new(format!("content/pages/{page_id}"))?;

    project.remove_directory_tree(&page_dir)?;
    remove_from_pages_index(
        &project,
        &RelativePath::new("content/pages/index.json")?,
        page_id,
    )?;

    if editor.locale(Locale::French).is_published() {
        record_gone_route(
            project_root,
            bezotcorp_site_common::FRENCH_LOCALE,
            editor.locale(Locale::French).slug(),
        )?;
    }
    if editor.locale(Locale::English).is_published() {
        record_gone_route(
            project_root,
            bezotcorp_site_common::ENGLISH_LOCALE,
            editor.locale(Locale::English).slug(),
        )?;
    }

    Ok(())
}

/// The home page and the blog's entry page are referenced by id from
/// content/index.json (homePageId, entryPageId); deleting either would
/// break the site build with no obvious error pointing back here.
fn reject_structural_page(project: &Directory, page_id: &str) -> io::Result<()> {
    let index: Value = Json::read(project, &RelativePath::new("content/index.json")?)?;

    let home_page_id = index
        .pointer("/sections/pages/homePageId")
        .and_then(Value::as_str);
    let blog_entry_page_id = index
        .pointer("/sections/blog/entryPageId")
        .and_then(Value::as_str);

    if home_page_id == Some(page_id) || blog_entry_page_id == Some(page_id) {
        return Err(invalid_input(format!(
            "page \"{page_id}\" cannot be deleted: it is referenced as a structural page (home page or blog entry page) in content/index.json"
        )));
    }

    Ok(())
}

fn remove_from_pages_index(
    project: &Directory,
    index_path: &RelativePath,
    page_id: &str,
) -> io::Result<()> {
    let mut index: Value = Json::read(project, index_path)?;
    let page_ids = index
        .get_mut("pageIds")
        .and_then(Value::as_array_mut)
        .ok_or_else(|| invalid_data("content/pages/index.json pageIds must be an array"))?;

    page_ids.retain(|id| id.as_str() != Some(page_id));

    Json::write(project, index_path, &index)?;

    Ok(())
}
