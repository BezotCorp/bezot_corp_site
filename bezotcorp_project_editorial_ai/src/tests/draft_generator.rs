use bezotcorp_site_common::Locale;
use serde_json::json;

use crate::draft_generator::{
    build_editor, build_editorial_prompt, editor_from_value,
    unescape_html_entities,
};

#[test]
fn builds_an_editor_state_from_a_well_formed_model_reply() {
    let value = json!({
        "fr": {
            "title": "Titre FR",
            "slug": "blog/titre-fr",
            "description": "Description FR",
            "paragraphs": ["Paragraphe FR un", "Paragraphe FR deux"]
        },
        "en": {
            "title": "Title EN",
            "slug": "blog/title-en",
            "description": "Description EN",
            "paragraphs": ["Paragraph EN"]
        }
    });

    let editor = editor_from_value(value).unwrap();

    assert!(editor.id().starts_with("ai-editorial-"));
    assert_eq!(editor.status(), "draft");
    assert_eq!(editor.author(), "BezotCorp AI");
    assert_eq!(editor.locale(Locale::French).title(), "Édito IA : Titre FR");
    assert_eq!(
        editor.locale(Locale::French).subtitle(),
        "Texte généré par IA, relu et publié par BezotCorp."
    );
    assert_eq!(editor.locale(Locale::French).slug(), "blog/titre-fr");
    assert_eq!(
        editor.locale(Locale::French).paragraphs(),
        vec![
            "Paragraphe FR un".to_string(),
            "Paragraphe FR deux".to_string()
        ]
    );
    assert_eq!(editor.locale(Locale::English).title(), "AI Editorial: Title EN");
    assert_eq!(
        editor.locale(Locale::English).subtitle(),
        "AI-generated, reviewed, and published by BezotCorp."
    );
    assert_eq!(editor.locale(Locale::English).paragraphs(), vec!["Paragraph EN".to_string()]);
}

#[test]
fn unescapes_html_entities_left_by_the_model() {
    assert_eq!(
        unescape_html_entities("L&#39;un des outils &amp; frameworks"),
        "L'un des outils & frameworks"
    );
    assert_eq!(
        unescape_html_entities("Rien à changer ici."),
        "Rien à changer ici."
    );
}

#[test]
fn draft_content_is_unescaped() {
    let value = json!({
        "fr": {
            "title": "Titre FR",
            "slug": "blog/titre-fr",
            "description": "Description FR",
            "paragraphs": ["L&#39;article parle de Rust &amp; WebAssembly."]
        },
        "en": {
            "title": "Title EN",
            "slug": "blog/title-en",
            "description": "Description EN",
            "paragraphs": ["Paragraph EN"]
        }
    });

    let editor = editor_from_value(value).unwrap();

    assert_eq!(
        editor.locale(Locale::French).paragraphs(),
        vec!["L'article parle de Rust & WebAssembly.".to_string()]
    );
}

#[test]
fn rejects_a_reply_missing_a_locale() {
    let value = json!({
        "fr": {
            "title": "Titre FR",
            "slug": "blog/titre-fr",
            "description": "Description FR",
            "paragraphs": ["Paragraphe FR"]
        }
    });

    assert!(editor_from_value(value).is_err());
}


#[test]
fn assisted_draft_has_no_editorial_branding() {
    let value = json!({
        "fr": {
            "title": "Titre FR",
            "slug": "blog/titre-fr",
            "description": "Description FR",
            "paragraphs": ["Paragraphe FR"]
        },
        "en": {
            "title": "Title EN",
            "slug": "blog/title-en",
            "description": "Description EN",
            "paragraphs": ["Paragraph EN"]
        }
    });

    let editor = build_editor(value, false).unwrap();

    assert!(!editor.id().starts_with("ai-editorial-"));
    assert_eq!(editor.status(), "draft");
    assert_eq!(editor.locale(Locale::French).title(), "Titre FR");
    assert_eq!(editor.locale(Locale::English).title(), "Title EN");
}

#[test]
fn editorial_prompt_allows_free_subject_selection() {
    let prompt = build_editorial_prompt(
        Some("Une identité éditoriale personnelle."),
        None,
    );

    assert!(prompt.contains("Une identité éditoriale personnelle."));
    assert!(prompt.contains("Choisis librement ton sujet"));
}

#[test]
fn editorial_prompt_accepts_a_proposed_subject() {
    let prompt = build_editorial_prompt(
        None,
        Some("La pérennité des logiciels libres"),
    );

    assert!(prompt.contains("La pérennité des logiciels libres"));
}
