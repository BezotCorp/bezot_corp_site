use serde::{Deserialize, Serialize};

use crate::current_date::today_yyyy_mm_dd;
use crate::locale::Locale;
use crate::post_field::PostField;
use crate::post_locale_editor::PostLocaleEditor;
use crate::post_monetization::PostMonetization;
use crate::unique_identifier::new_uuid;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PostEditorState {
    id: String,
    date: String,
    status: String,
    author: String,
    fr: PostLocaleEditor,
    en: PostLocaleEditor,
}

impl PostEditorState {
    pub fn new(
        id: String,
        date: String,
        status: String,
        author: String,
        fr: PostLocaleEditor,
        en: PostLocaleEditor,
    ) -> Self {
        Self {
            id,
            date,
            status,
            author,
            fr,
            en,
        }
    }

    pub fn draft(id: String, author: &str) -> Self {
        Self {
            id,
            author: author.to_string(),
            ..Self::default()
        }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn date(&self) -> &str {
        &self.date
    }

    pub fn status(&self) -> &str {
        &self.status
    }

    pub fn author(&self) -> &str {
        &self.author
    }

    pub fn locale(&self, locale: Locale) -> &PostLocaleEditor {
        match locale {
            Locale::French => &self.fr,
            Locale::English => &self.en,
        }
    }

    pub fn monetization(&self) -> PostMonetization {
        match (self.fr.has_affiliate(), self.en.has_affiliate()) {
            (true, true) => PostMonetization::Both,
            (true, false) => PostMonetization::FrenchOnly,
            (false, true) => PostMonetization::EnglishOnly,
            (false, false) => PostMonetization::Nothing,
        }
    }

    pub fn change_date(&mut self, date: String) {
        self.date = date;
    }

    pub fn change_status(&mut self, status: String) {
        self.status = status;
    }

    pub fn change_author(&mut self, author: String) {
        self.author = author;
    }

    pub fn mark_draft(&mut self) {
        self.status = "draft".to_string();
    }

    pub fn publish(&mut self) {
        self.status = "published".to_string();
    }

    pub fn archive(&mut self) {
        self.status = "archived".to_string();
    }

    /// Keeps the identity of the article this one is a new version of.
    pub fn continue_from(&mut self, previous: &Self) {
        self.id = previous.id.clone();
        self.author = previous.author.clone();
        self.date = previous.date.clone();
    }

    pub fn rewrite(
        &mut self,
        locale: Locale,
        title: String,
        slug: String,
        description: String,
        paragraphs: Vec<String>,
    ) {
        self.locale_mut(locale)
            .rewrite(title, slug, description, paragraphs);
    }

    pub fn change_field(&mut self, locale: Locale, field: PostField, value: String) {
        self.locale_mut(locale).change(field, value);
    }

    pub fn add_paragraph(&mut self, locale: Locale) {
        self.locale_mut(locale).add_paragraph();
    }

    pub fn change_paragraph(&mut self, locale: Locale, index: usize, value: String) {
        self.locale_mut(locale).change_paragraph(index, value);
    }

    pub fn remove_paragraph(&mut self, locale: Locale, index: usize) {
        self.locale_mut(locale).remove_paragraph(index);
    }

    pub fn move_paragraph_up(&mut self, locale: Locale, index: usize) {
        self.locale_mut(locale).move_paragraph_up(index);
    }

    pub fn move_paragraph_down(&mut self, locale: Locale, index: usize) {
        self.locale_mut(locale).move_paragraph_down(index);
    }

    pub fn disclose(&mut self, locale: Locale, title_prefix: &str, subtitle: &str) {
        self.locale_mut(locale).disclose(title_prefix, subtitle);
    }

    pub fn apply_seo_template(&mut self) {
        self.mark_draft();
        self.author = "BezotCorp".to_string();
        self.fr.apply_seo_template(
            "Un article BezotCorp conçu pour répondre clairement à une question précise et améliorer la visibilité organique du site.",
            "Commence par une réponse directe au problème du lecteur, puis développe les critères de décision, les limites et les étapes concrètes à suivre. L’objectif est de publier un contenu utile, compréhensible et assez précis pour être référencé sur une requête longue traîne.",
        );
        self.en.apply_seo_template(
            "A BezotCorp article designed to answer a focused question clearly and improve the site's organic visibility.",
            "Start with a direct answer to the reader's problem, then explain the decision criteria, the limits, and the concrete next steps. The goal is to publish useful, understandable, and precise content that can rank for a long-tail query.",
        );
    }

    pub fn apply_monetized_template(&mut self) {
        self.apply_seo_template();
        self.fr.apply_affiliate_template(
            "Ressource recommandée",
            "Un outil ou une ressource complémentaire pour passer plus vite de l’idée à l’action.",
            "Voir l’offre",
            "Lien affilié ou sponsorisé.",
        );
        self.en.apply_affiliate_template(
            "Recommended resource",
            "A complementary tool or resource to move faster from idea to action.",
            "View offer",
            "Affiliate or sponsored link.",
        );
    }

    pub fn clear_affiliate(&mut self) {
        self.fr.clear_affiliate();
        self.en.clear_affiliate();
    }

    fn locale_mut(&mut self, locale: Locale) -> &mut PostLocaleEditor {
        match locale {
            Locale::French => &mut self.fr,
            Locale::English => &mut self.en,
        }
    }
}

impl Default for PostEditorState {
    fn default() -> Self {
        Self {
            id: new_uuid(),
            date: today_yyyy_mm_dd(),
            status: "draft".to_string(),
            author: "BezotCorp".to_string(),
            fr: PostLocaleEditor::french_default(),
            en: PostLocaleEditor::english_default(),
        }
    }
}
