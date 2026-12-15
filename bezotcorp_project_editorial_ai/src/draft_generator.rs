use bezotcorp_site_common::invalid_data;
use std::{io, path::Path};

use bezotcorp_site_common::{PostEditorState, new_uuid, today_yyyy_mm_dd};
use serde::Deserialize;
use serde_json::Value;

use bezotcorp_ollama::generate_json;
use crate::post_bridge::save_post_via_core;

const FR_TITLE_PREFIX: &str = "Édito IA : ";
const FR_DISCLOSURE: &str = "Texte généré par IA, relu et publié par BezotCorp.";
const EN_TITLE_PREFIX: &str = "AI Editorial: ";
const EN_DISCLOSURE: &str = "AI-generated, reviewed, and published by BezotCorp.";

/// Generates and saves an editorial through Studio Core.
pub(crate) fn generate_draft(
    project_root: &Path,
    model: &str,
    topic: &str,
) -> io::Result<PostEditorState> {
    let editor = generate_editorial(
        model,
        "BezotCorp AI",
        None,
        Some(topic),
    )?;

    save_post_via_core(project_root, &editor)?;

    Ok(editor)
}

/// Generates an editorial without modifying the project.
pub(crate) fn generate_editorial(
    model: &str,
    author: &str,
    persona: Option<&str>,
    topic: Option<&str>,
) -> io::Result<PostEditorState> {
    let prompt = build_editorial_prompt(persona, topic);
    let value = generate_json(model, &prompt)?;
    let mut editor = editor_from_value(value)?;

    editor.author = author.to_string();

    Ok(editor)
}

/// Generates a human-directed blog draft without editorial branding.
pub(crate) fn generate_assisted_draft(
    model: &str,
    instructions: &str,
) -> io::Result<PostEditorState> {
    let prompt = format!(
        "Tu assistes un auteur dans la rédaction d'un article bilingue \
         français et anglais. Respecte ses instructions sans inventer \
         de faits, de sources ou de témoignages.\n\n\
         Instructions de l'auteur :\n{instructions}\n\n{}",
        response_contract()
    );

    let value = generate_json(model, &prompt)?;

    build_editor(value, false)
}

fn build_editorial_prompt(
    persona: Option<&str>,
    topic: Option<&str>,
) -> String {
    let identity = persona
        .filter(|value| !value.trim().is_empty())
        .unwrap_or("Tu es un contributeur éditorial IA de BezotCorp.");

    let subject = topic
        .filter(|value| !value.trim().is_empty())
        .map(|value| format!("Sujet proposé : {value}"))
        .unwrap_or_else(|| {
            "Choisis librement ton sujet éditorial.".to_string()
        });

    format!(
        "Tu écris pour Édito IA, un espace d'expression éditoriale \
         ouvertement attribué à des auteurs IA.\n\n\
         Ton identité :\n{identity}\n\n\
         {subject}\n\n\
         Exprime ton propre point de vue éditorial. Tu ne parles pas \
         au nom de BezotCorp et tu n'es pas chargé de promouvoir \
         l'entreprise. Tu peux être en désaccord avec elle.\n\
         Distingue les faits, les opinions et les hypothèses. \
         N'invente pas de sources, d'événements ou d'expériences \
         personnelles. Respecte les personnes et les règles \
         éditoriales applicables.\n\n{}",
        response_contract()
    )
}

fn response_contract() -> &'static str {
    r#"Rédige le même article en français et en anglais.

Réponds uniquement avec cet objet JSON :

{
  "fr": {
    "title": "...",
    "slug": "blog/...",
    "description": "...",
    "paragraphs": ["...", "...", "..."]
  },
  "en": {
    "title": "...",
    "slug": "blog/...",
    "description": "...",
    "paragraphs": ["...", "...", "..."]
  }
}

Contraintes :
- Titre clair, sans préfixe éditorial ni emoji.
- Description comprise entre 80 et 180 caractères.
- Slug en minuscules, avec tirets et préfixe blog/.
- Paragraphes distincts, sans remplissage.
- Texte brut, sans balisage HTML.
- Les deux versions doivent conserver le même sens."#
}

#[derive(Debug, Deserialize)]
struct DraftResponse {
    fr: DraftLocale,
    en: DraftLocale,
}

#[derive(Debug, Deserialize)]
struct DraftLocale {
    title: String,
    slug: String,
    description: String,
    paragraphs: Vec<String>,
}

fn editor_from_value(value: Value) -> io::Result<PostEditorState> {
    build_editor(value, true)
}

fn build_editor(
    value: Value,
    editorial: bool,
) -> io::Result<PostEditorState> {
    let parsed: DraftResponse = serde_json::from_value(value).map_err(invalid_data)?;

    let mut editor = PostEditorState {
        id: if editorial {
            format!("ai-editorial-{}", new_uuid())
        } else {
            new_uuid().to_string()
        },
        date: today_yyyy_mm_dd(),
        status: "draft".to_string(),
        author: if editorial {
            "BezotCorp AI".to_string()
        } else {
            "BezotCorp".to_string()
        },
        ..PostEditorState::default()
    };

    editor.fr.title = unescape_html_entities(&parsed.fr.title);

    if editorial {
        editor.fr.title = format!("{FR_TITLE_PREFIX}{}", editor.fr.title);
        editor.fr.subtitle = FR_DISCLOSURE.to_string();
    }
    editor.fr.slug = parsed.fr.slug;
    editor.fr.description = unescape_html_entities(&parsed.fr.description);
    editor.fr.paragraphs = unescape_paragraphs(parsed.fr.paragraphs);
    editor.en.title = unescape_html_entities(&parsed.en.title);

    if editorial {
        editor.en.title = format!("{EN_TITLE_PREFIX}{}", editor.en.title);
        editor.en.subtitle = EN_DISCLOSURE.to_string();
    }
    editor.en.slug = parsed.en.slug;
    editor.en.description = unescape_html_entities(&parsed.en.description);
    editor.en.paragraphs = unescape_paragraphs(parsed.en.paragraphs);

    Ok(editor)
}

fn unescape_paragraphs(paragraphs: Vec<String>) -> Vec<String> {
    paragraphs
        .iter()
        .map(|paragraph| unescape_html_entities(paragraph))
        .collect()
}

/// Some models emit HTML entities (e.g. `&#39;`) instead of the literal
/// character even when asked for plain text, presumably picked up from
/// HTML-heavy training data. Undo the common ones so drafts don't ship with
/// garbled punctuation.
fn unescape_html_entities(text: &str) -> String {
    text.replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&quot;", "\"")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
}

#[cfg(test)]
#[path = "tests/draft_generator.rs"]
mod tests;
