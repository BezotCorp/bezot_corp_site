use std::io;
use std::path::Path;

use bezotcorp_site_common::{BlockDataset, Locale, PageEditorState, invalid_data};
use bezotcorp_site_filesystem::{Directory, Json, RelativePath};
use serde_json::Value;

use crate::page_document::{PageIndexDocument, PageLocaleContentDocument};
use crate::page_reader::load_page_editor;
use crate::redirect_writer::record_slug_redirect;

pub(crate) fn save_page(project_root: &Path, editor: &PageEditorState) -> io::Result<()> {
    validate_editor(editor)?;
    record_slug_redirects_if_changed(project_root, editor)?;

    let project = Directory::open(project_root)?;
    let page_dir = RelativePath::new(format!("content/pages/{}", editor.id()))?;
    project.create_directories(&page_dir)?;

    // Each file is replaced atomically; the page is several files and is
    // not one transaction. The index registers the page last.
    Json::write(
        &project,
        &page_dir.join(&RelativePath::new("index.json")?),
        &PageIndexDocument::from(editor),
    )?;
    Json::write(
        &project,
        &page_dir.join(&RelativePath::new(format!(
            "{}.json",
            bezotcorp_site_common::FRENCH_LOCALE
        ))?),
        &PageLocaleContentDocument::from(editor.locale(Locale::French)),
    )?;
    Json::write(
        &project,
        &page_dir.join(&RelativePath::new(format!(
            "{}.json",
            bezotcorp_site_common::ENGLISH_LOCALE
        ))?),
        &PageLocaleContentDocument::from(editor.locale(Locale::English)),
    )?;

    register_page_id(
        &project,
        &RelativePath::new("content/pages/index.json")?,
        editor.id(),
    )
}

fn record_slug_redirects_if_changed(
    project_root: &Path,
    editor: &PageEditorState,
) -> io::Result<()> {
    let Ok(previous) = load_page_editor(project_root, editor.id()) else {
        return Ok(());
    };

    record_slug_redirect(
        project_root,
        bezotcorp_site_common::FRENCH_LOCALE,
        previous.locale(Locale::French).slug(),
        editor.locale(Locale::French).slug(),
    )?;
    record_slug_redirect(
        project_root,
        bezotcorp_site_common::ENGLISH_LOCALE,
        previous.locale(Locale::English).slug(),
        editor.locale(Locale::English).slug(),
    )
}

fn validate_editor(editor: &PageEditorState) -> io::Result<()> {
    editor.validate(&BlockDataset::load()?)
}

fn register_page_id(
    project: &Directory,
    index_path: &RelativePath,
    page_id: &str,
) -> io::Result<()> {
    let mut index: Value = Json::read(project, index_path)?;
    let page_ids = index
        .get_mut("pageIds")
        .and_then(Value::as_array_mut)
        .ok_or_else(|| invalid_data("content/pages/index.json pageIds must be an array"))?;

    let already_indexed = page_ids.iter().any(|id| id.as_str() == Some(page_id));

    if !already_indexed {
        page_ids.push(Value::String(page_id.to_string()));
        Json::write(project, index_path, &index)?;
    }

    Ok(())
}
