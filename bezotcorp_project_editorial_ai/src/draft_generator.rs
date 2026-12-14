use bezotcorp_site_common::invalid_data;
use std::{io, path::Path};

use bezotcorp_site_common::{PostEditorState, new_uuid, today_yyyy_mm_dd};
use serde::Deserialize;
use serde_json::Value;

use crate::ollama_client::generate_json;
use crate::post_bridge::save_post_via_core;

const FR_TITLE_PREFIX: &str = "Édito IA : ";
const FR_DISCLOSURE: &str = "Texte généré par IA, relu et publié par BezotCorp.";
const EN_TITLE_PREFIX: &str = "AI Editorial: ";
const EN_DISCLOSURE: &str = "AI-generated, reviewed, and published by BezotCorp.";

/// Generates an "Édito IA" piece on the given topic with a local Ollama
/// model and saves it through bezotcorp_project_studio_core, exactly as the
/// studio UI would. "Édito IA" is BezotCorp's transparent AI-editorial
/// column — content openly labeled as AI-written and human-reviewed, not a
/// ghostwritten post passed off as a regular human-authored one. The title
/// prefix and disclosure subtitle are applied here in code (not left to the
/// model) so every generated piece carries them consistently, and the id is
/// prefixed "ai-editorial-" so `audit` picks it up.
pub(crate) fn generate_draft(
    project_root: &Path,
    model: &str,
    topic: &str,
) -> io::Result<PostEditorState> {
    let prompt = build_prompt(topic);
    let value = generate_json(model, &prompt)?;
    let editor = editor_from_value(value)?;

    save_post_via_core(project_root, &editor)?;

    Ok(editor)
}

fn build_prompt(topic: &str) -> String {
    format!(
        "Tu rédiges pour « Édito IA », la rubrique éditoriale transparente de BezotCorp (un studio logiciel) : l'IA écrit, BezotCorp relit et publie ouvertement sous ce label — ce n'est pas un article générique fait passer pour un texte humain.\n\
Rédige un texte d'opinion/analyse bilingue (français et anglais) sur ce sujet : \"{topic}\". Adopte un ton de recul et d'analyse, à la première personne du pluriel (« nous », « chez BezotCorp »), pas un article SEO générique de type tutoriel.\n\
\n\
Réponds STRICTEMENT avec un objet JSON de cette forme exacte, sans aucun texte avant ou après :\n\
{{\n\
  \"fr\": {{\"title\": \"...\", \"slug\": \"blog/...\", \"description\": \"...\", \"paragraphs\": [\"...\", \"...\", \"...\"]}},\n\
  \"en\": {{\"title\": \"...\", \"slug\": \"blog/...\", \"description\": \"...\", \"paragraphs\": [\"...\", \"...\", \"...\"]}}\n\
}}\n\
\n\
Contraintes :\n\
- \"title\" : le sujet de l'édito SANS préfixe (le préfixe « Édito IA : » est ajouté automatiquement ensuite), clair et spécifique, sans emoji.\n\
- \"paragraphs\" : 3 à 5 paragraphes distincts, chacun une idée ou un argument, 40 à 90 mots chacun, pas de remplissage. Ne pas tout mettre dans un seul paragraphe.\n\
- \"description\" : entre 80 et 180 caractères, résume la thèse de l'édito.\n\
- \"slug\" : minuscules, tirets, préfixé par \"blog/\", cohérent entre fr et en pour le même sujet."
    )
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
    let parsed: DraftResponse = serde_json::from_value(value).map_err(invalid_data)?;

    let mut editor = PostEditorState {
        id: format!("ai-editorial-{}", new_uuid()),
        date: today_yyyy_mm_dd(),
        status: "draft".to_string(),
        author: "BezotCorp AI".to_string(),
        ..PostEditorState::default()
    };

    editor.fr.title = format!(
        "{FR_TITLE_PREFIX}{}",
        unescape_html_entities(&parsed.fr.title)
    );
    editor.fr.subtitle = FR_DISCLOSURE.to_string();
    editor.fr.slug = parsed.fr.slug;
    editor.fr.description = unescape_html_entities(&parsed.fr.description);
    editor.fr.paragraphs = unescape_paragraphs(parsed.fr.paragraphs);
    editor.en.title = format!(
        "{EN_TITLE_PREFIX}{}",
        unescape_html_entities(&parsed.en.title)
    );
    editor.en.subtitle = EN_DISCLOSURE.to_string();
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
