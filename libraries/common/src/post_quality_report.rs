use serde::Serialize;

use crate::locale::Locale;
use crate::post_editor_state::PostEditorState;
use crate::post_quality_check::PostQualityCheck;

#[derive(Debug, Clone, Serialize)]
pub struct PostQualityReport {
    score: u8,
    reading_minutes: usize,
    french_words: usize,
    english_words: usize,
    checks: Vec<PostQualityCheck>,
    recommendations: Vec<String>,
}

impl PostQualityReport {
    pub fn analyze(editor: &PostEditorState) -> Self {
        let fr = editor.locale(Locale::French);
        let en = editor.locale(Locale::English);
        let french_words = fr.word_count();
        let english_words = en.word_count();
        let total_words = french_words + english_words;
        let reading_minutes = (total_words / 220).max(1);

        let checks = vec![
            PostQualityCheck::new("Titre FR", fr.has_title()),
            PostQualityCheck::new("Titre EN", en.has_title()),
            PostQualityCheck::new("Slug FR/EN", fr.has_slug() && en.has_slug()),
            PostQualityCheck::new(
                "Descriptions SEO",
                fr.has_seo_description() && en.has_seo_description(),
            ),
            PostQualityCheck::new(
                "Contenu éditorial",
                french_words >= 120 && english_words >= 120,
            ),
            PostQualityCheck::new("Auteur", !editor.author().trim().is_empty()),
            PostQualityCheck::new("Date", editor.date().len() == 10),
            PostQualityCheck::new("Monétisation", fr.has_affiliate() || en.has_affiliate()),
        ];
        let score = ((checks.iter().filter(|check| check.passed()).count() * 100) / checks.len())
            .try_into()
            .unwrap_or(0);
        let recommendations = Self::recommend(editor, french_words, english_words);

        Self {
            score,
            reading_minutes,
            french_words,
            english_words,
            checks,
            recommendations,
        }
    }

    pub fn score(&self) -> u8 {
        self.score
    }

    pub fn reading_minutes(&self) -> usize {
        self.reading_minutes
    }

    pub fn french_words(&self) -> usize {
        self.french_words
    }

    pub fn english_words(&self) -> usize {
        self.english_words
    }

    pub fn checks(&self) -> &[PostQualityCheck] {
        &self.checks
    }

    pub fn recommendations(&self) -> &[String] {
        &self.recommendations
    }

    fn recommend(
        editor: &PostEditorState,
        french_words: usize,
        english_words: usize,
    ) -> Vec<String> {
        let fr = editor.locale(Locale::French);
        let en = editor.locale(Locale::English);
        let mut recommendations = Vec::new();

        if !fr.has_long_enough_description() {
            recommendations.push("Allonger la description SEO française.".to_string());
        }

        if !en.has_long_enough_description() {
            recommendations.push("Allonger la description SEO anglaise.".to_string());
        }

        if french_words < 120 {
            recommendations.push("Ajouter du contenu français avant publication.".to_string());
        }

        if english_words < 120 {
            recommendations.push("Ajouter du contenu anglais avant publication.".to_string());
        }

        if !fr.has_affiliate() && !en.has_affiliate() {
            recommendations.push(
                "Ajouter un encart affilié ou sponsorisé si l’article s’y prête.".to_string(),
            );
        }

        if recommendations.is_empty() {
            recommendations.push("Article prêt pour une relecture finale.".to_string());
        }

        recommendations
    }
}
