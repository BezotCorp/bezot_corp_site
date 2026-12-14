use std::io;
use std::path::Path;

use bezotcorp_site_common::{
    PageEditorState, PageLocaleEditor,
    block_definition::{BlockDataset, load_block_dataset},
    invalid_data, invalid_input, validate_blocks,
};
use bezotcorp_site_filesystem::{Directory, RelativePath, Json};
use serde_json::Value;

use crate::page_document::{PageIndexDocument, PageLocaleContentDocument};
use crate::page_reader::load_page_editor;
use crate::redirect_writer::record_slug_redirect;

pub(crate) fn save_page(project_root: &Path, editor: &PageEditorState) -> io::Result<()> {
    validate_editor(editor)?;
    record_slug_redirects_if_changed(project_root, editor)?;

    let project = Directory::open(project_root)?;
    let page_dir = RelativePath::new(format!("content/pages/{}", editor.id))?;
    project.create_directories(&page_dir)?;

    // Each file is replaced atomically; the page is several files and is
    // not one transaction. The index registers the page last.
    Json::write(&project, 
        &page_dir.join(&RelativePath::new("index.json")?),
        &PageIndexDocument::from(editor),
    )?;
    Json::write(&project, 
        &page_dir.join(&RelativePath::new(format!(
            "{}.json",
            bezotcorp_site_common::FRENCH_LOCALE
        ))?),
        &PageLocaleContentDocument::from(&editor.fr),
    )?;
    Json::write(&project, 
        &page_dir.join(&RelativePath::new(format!(
            "{}.json",
            bezotcorp_site_common::ENGLISH_LOCALE
        ))?),
        &PageLocaleContentDocument::from(&editor.en),
    )?;

    register_page_id(
        &project,
        &RelativePath::new("content/pages/index.json")?,
        &editor.id,
    )
}

fn record_slug_redirects_if_changed(
    project_root: &Path,
    editor: &PageEditorState,
) -> io::Result<()> {
    let Ok(previous) = load_page_editor(project_root, &editor.id) else {
        return Ok(());
    };

    record_slug_redirect(
        project_root,
        bezotcorp_site_common::FRENCH_LOCALE,
        &previous.fr.slug,
        &editor.fr.slug,
    )?;
    record_slug_redirect(
        project_root,
        bezotcorp_site_common::ENGLISH_LOCALE,
        &previous.en.slug,
        &editor.en.slug,
    )
}

fn validate_editor(editor: &PageEditorState) -> io::Result<()> {
    validate_id(&editor.id)?;
    let dataset = load_block_dataset()?;
    validate_locale("français", &editor.fr, &dataset)?;
    validate_locale("anglais", &editor.en, &dataset)
}

fn validate_id(value: &str) -> io::Result<()> {
    let valid = !value.is_empty()
        && value.chars().all(|character| {
            character.is_ascii_lowercase() || character.is_ascii_digit() || character == '-'
        });

    if valid {
        Ok(())
    } else {
        Err(invalid_input(
            "L’identifiant de page doit contenir uniquement des lettres minuscules, des chiffres et des tirets",
        ))
    }
}

fn validate_locale(
    locale_label: &str,
    editor: &PageLocaleEditor,
    dataset: &BlockDataset,
) -> io::Result<()> {
    validate_required(&format!("Le statut ({locale_label})"), &editor.status)?;
    validate_required(
        &format!("La date de mise à jour ({locale_label})"),
        &editor.updated_at,
    )?;
    validate_required(&format!("Le titre SEO ({locale_label})"), &editor.title)?;

    if editor.blocks.is_empty() {
        return Err(invalid_input(format!(
            "La page doit contenir au moins un bloc ({locale_label})"
        )));
    }

    let blocks = serde_json::to_value(&editor.blocks).map_err(invalid_data)?;

    validate_blocks(Some(&blocks), &format!("page ({locale_label})"), dataset)
        .map_err(|error| invalid_input(error.to_string()))
}

fn validate_required(field_label: &str, value: &str) -> io::Result<()> {
    if value.trim().is_empty() {
        Err(invalid_input(format!("{field_label} est obligatoire")))
    } else {
        Ok(())
    }
}

fn register_page_id(
    project: &Directory,
    index_path: &RelativePath,
    page_id: &str,
) -> io::Result<()> {
    let mut index: Value = Json::read(&project, index_path)?;
    let page_ids = index
        .get_mut("pageIds")
        .and_then(Value::as_array_mut)
        .ok_or_else(|| invalid_data("content/pages/index.json pageIds must be an array"))?;

    let already_indexed = page_ids.iter().any(|id| id.as_str() == Some(page_id));

    if !already_indexed {
        page_ids.push(Value::String(page_id.to_string()));
        Json::write(&project, index_path, &index)?;
    }

    Ok(())
}
