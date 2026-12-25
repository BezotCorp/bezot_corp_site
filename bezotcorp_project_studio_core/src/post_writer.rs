use std::io;
use std::path::Path;

use bezotcorp_site_common::{BlockDataset, Locale, PostEditorState, invalid_data, invalid_input};
use bezotcorp_site_filesystem::{Directory, RelativePath, Json};
use serde_json::Value;

use crate::post_document::PostDocument;
use crate::post_reader::load_post_editor;
use crate::redirect_writer::record_slug_redirect;

pub(crate) fn save_post(project_root: &Path, editor: &PostEditorState) -> io::Result<()> {
    validate_editor(editor)?;
    record_slug_redirects_if_changed(project_root, editor)?;

    let project = Directory::open(project_root)?;
    let post_relative_path = format!("posts/{}/{}.json", editor.date(), editor.id());
    let post_path = RelativePath::new(format!("content/blog/{post_relative_path}"))?;

    // The document is written before the index lists it: an interruption
    // between the two leaves an unlisted document, never a dangling entry.
    write_post_document(&project, &post_path, editor)?;
    update_blog_index(
        &project,
        &RelativePath::new("content/blog/index.json")?,
        &post_relative_path,
    )
}

fn record_slug_redirects_if_changed(
    project_root: &Path,
    editor: &PostEditorState,
) -> io::Result<()> {
    let Ok(previous) = load_post_editor(project_root, editor.id()) else {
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

fn validate_editor(editor: &PostEditorState) -> io::Result<()> {
    validate_slug_part("post id", editor.id())?;
    validate_date(editor.date())?;
    validate_required("Le statut", editor.status())?;
    validate_required("L’auteur", editor.author())?;
    validate_required("Le titre français", editor.locale(Locale::French).title())?;
    validate_required("Le slug français", editor.locale(Locale::French).slug())?;
    validate_paragraphs("français", editor.locale(Locale::French).paragraphs())?;
    validate_required("Le titre anglais", editor.locale(Locale::English).title())?;
    validate_required("Le slug anglais", editor.locale(Locale::English).slug())?;
    validate_paragraphs("anglais", editor.locale(Locale::English).paragraphs())?;

    // The blocks the post will be saved as obey the same dataset rules as the
    // blocks of a page: required fields, non-blank text, https URLs.
    let dataset = BlockDataset::load()?;
    let document = PostDocument::from(editor);

    for (locale_label, locale) in [
        ("français", bezotcorp_site_common::FRENCH_LOCALE),
        ("anglais", bezotcorp_site_common::ENGLISH_LOCALE),
    ] {
        validate_document_blocks(&document, locale, locale_label, &dataset)?;
    }

    Ok(())
}

fn validate_document_blocks(
    document: &PostDocument,
    locale: &str,
    locale_label: &str,
    dataset: &BlockDataset,
) -> io::Result<()> {
    let blocks = serde_json::to_value(&document.locales[locale].blocks).map_err(invalid_data)?;

    dataset
        .validate_blocks(Some(&blocks), &format!("article ({locale_label})"))
        .map_err(|error| invalid_input(error.to_string()))
}

fn validate_paragraphs(locale_label: &str, paragraphs: &[String]) -> io::Result<()> {
    if paragraphs.is_empty() {
        return Err(invalid_input(format!(
            "L’article doit contenir au moins un paragraphe ({locale_label})"
        )));
    }

    Ok(())
}

fn validate_required(label: &str, value: &str) -> io::Result<()> {
    if value.trim().is_empty() {
        return Err(invalid_input(format!("{label} est obligatoire")));
    }

    Ok(())
}

fn validate_slug_part(label: &str, value: &str) -> io::Result<()> {
    validate_required(label, value)?;

    if value.chars().all(|character| {
        character.is_ascii_lowercase() || character.is_ascii_digit() || character == '-'
    }) {
        Ok(())
    } else {
        Err(invalid_input(format!(
            "{label} doit contenir uniquement des lettres minuscules, des chiffres et des tirets"
        )))
    }
}

fn validate_date(value: &str) -> io::Result<()> {
    let valid = value.len() == 10
        && value.chars().enumerate().all(|(index, character)| {
            matches!(index, 4 | 7) == (character == '-')
                && (character.is_ascii_digit() || character == '-')
        });

    if valid {
        Ok(())
    } else {
        Err(invalid_input("La date doit utiliser le format YYYY-MM-DD"))
    }
}

fn write_post_document(
    project: &Directory,
    post_path: &RelativePath,
    editor: &PostEditorState,
) -> io::Result<()> {
    if let Some(parent) = post_path.as_ref().parent() {
        project.create_directories(&RelativePath::new(parent)?)?;
    }

    Json::write(&project, post_path, &PostDocument::from(editor))?;

    Ok(())
}

fn update_blog_index(
    project: &Directory,
    index_path: &RelativePath,
    post_relative_path: &str,
) -> io::Result<()> {
    let mut index: Value = Json::read(&project, index_path)?;
    let post_paths = index
        .get_mut("postPaths")
        .and_then(Value::as_array_mut)
        .ok_or_else(|| invalid_data("content/blog/index.json postPaths must be an array"))?;

    let already_indexed = post_paths
        .iter()
        .any(|path| path.as_str() == Some(post_relative_path));

    if !already_indexed {
        post_paths.insert(0, Value::String(post_relative_path.to_string()));
        Json::write(&project, index_path, &index)?;
    }

    Ok(())
}
