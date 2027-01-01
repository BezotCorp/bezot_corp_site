use serde::{Deserialize, Serialize};

use crate::post_field::PostField;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PostLocaleEditor {
    title: String,
    #[serde(default)]
    subtitle: String,
    slug: String,
    description: String,
    #[serde(default)]
    og_image: String,
    paragraphs: Vec<String>,
    #[serde(default)]
    affiliate_title: String,
    #[serde(default)]
    affiliate_text: String,
    #[serde(default)]
    affiliate_url: String,
    #[serde(default)]
    affiliate_label: String,
    #[serde(default)]
    affiliate_disclosure: String,
}

impl PostLocaleEditor {
    pub fn new(title: String, slug: String, description: String, paragraphs: Vec<String>) -> Self {
        Self {
            title,
            subtitle: String::new(),
            slug,
            description,
            og_image: String::new(),
            paragraphs,
            affiliate_title: String::new(),
            affiliate_text: String::new(),
            affiliate_url: String::new(),
            affiliate_label: String::new(),
            affiliate_disclosure: String::new(),
        }
    }

    pub(crate) fn french_default() -> Self {
        Self {
            title: "Nouvel article BezotCorp".to_string(),
            subtitle: String::new(),
            slug: "blog/nouvel-article".to_string(),
            description: "Article édité depuis BezotCorp Project Studio.".to_string(),
            og_image: "/og/bezotcorp-default.png".to_string(),
            paragraphs: vec!["Texte de l’article à compléter.".to_string()],
            affiliate_title: String::new(),
            affiliate_text: String::new(),
            affiliate_url: String::new(),
            affiliate_label: "Voir l’offre".to_string(),
            affiliate_disclosure: "Lien affilié ou sponsorisé.".to_string(),
        }
    }

    pub(crate) fn english_default() -> Self {
        Self {
            title: "New BezotCorp article".to_string(),
            subtitle: String::new(),
            slug: "blog/new-article".to_string(),
            description: "Article edited from BezotCorp Project Studio.".to_string(),
            og_image: "/og/bezotcorp-default.png".to_string(),
            paragraphs: vec!["Article text to complete.".to_string()],
            affiliate_title: String::new(),
            affiliate_text: String::new(),
            affiliate_url: String::new(),
            affiliate_label: "View offer".to_string(),
            affiliate_disclosure: "Affiliate or sponsored link.".to_string(),
        }
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn subtitle(&self) -> &str {
        &self.subtitle
    }

    pub fn slug(&self) -> &str {
        &self.slug
    }

    pub fn description(&self) -> &str {
        &self.description
    }

    pub fn og_image(&self) -> &str {
        &self.og_image
    }

    pub fn affiliate_title(&self) -> &str {
        &self.affiliate_title
    }

    pub fn affiliate_text(&self) -> &str {
        &self.affiliate_text
    }

    pub fn affiliate_url(&self) -> &str {
        &self.affiliate_url
    }

    pub fn affiliate_label(&self) -> &str {
        &self.affiliate_label
    }

    pub fn affiliate_disclosure(&self) -> &str {
        &self.affiliate_disclosure
    }

    pub fn paragraphs(&self) -> &[String] {
        &self.paragraphs
    }

    pub fn has_affiliate(&self) -> bool {
        !self.affiliate_url.trim().is_empty()
    }

    pub(crate) fn has_title(&self) -> bool {
        !self.title.trim().is_empty()
    }

    pub(crate) fn has_slug(&self) -> bool {
        !self.slug.trim().is_empty()
    }

    pub(crate) fn has_long_enough_description(&self) -> bool {
        self.description.chars().count() >= 80
    }

    pub(crate) fn has_seo_description(&self) -> bool {
        (80..=180).contains(&self.description.chars().count())
    }

    pub(crate) fn word_count(&self) -> usize {
        self.paragraphs
            .iter()
            .map(|paragraph| paragraph.split_whitespace().count())
            .sum()
    }

    pub(crate) fn change(&mut self, field: PostField, value: String) {
        let target = match field {
            PostField::Title => &mut self.title,
            PostField::Subtitle => &mut self.subtitle,
            PostField::Slug => &mut self.slug,
            PostField::Description => &mut self.description,
            PostField::OgImage => &mut self.og_image,
            PostField::AffiliateTitle => &mut self.affiliate_title,
            PostField::AffiliateText => &mut self.affiliate_text,
            PostField::AffiliateUrl => &mut self.affiliate_url,
            PostField::AffiliateLabel => &mut self.affiliate_label,
            PostField::AffiliateDisclosure => &mut self.affiliate_disclosure,
        };

        *target = value;
    }

    pub(crate) fn rewrite(
        &mut self,
        title: String,
        slug: String,
        description: String,
        paragraphs: Vec<String>,
    ) {
        self.title = title;
        self.slug = slug;
        self.description = description;
        self.paragraphs = paragraphs;
    }

    pub(crate) fn disclose(&mut self, title_prefix: &str, subtitle: &str) {
        self.title = format!("{title_prefix}{}", self.title);
        self.subtitle = subtitle.to_string();
    }

    pub(crate) fn add_paragraph(&mut self) {
        self.paragraphs.push(String::new());
    }

    pub(crate) fn change_paragraph(&mut self, index: usize, value: String) {
        if let Some(paragraph) = self.paragraphs.get_mut(index) {
            *paragraph = value;
        }
    }

    pub(crate) fn remove_paragraph(&mut self, index: usize) {
        if index < self.paragraphs.len() {
            self.paragraphs.remove(index);
        }
    }

    pub(crate) fn move_paragraph_up(&mut self, index: usize) {
        if index > 0 && index < self.paragraphs.len() {
            self.paragraphs.swap(index - 1, index);
        }
    }

    pub(crate) fn move_paragraph_down(&mut self, index: usize) {
        if index + 1 < self.paragraphs.len() {
            self.paragraphs.swap(index, index + 1);
        }
    }

    pub(crate) fn apply_seo_template(&mut self, description: &str, paragraph: &str) {
        self.description = description.to_string();
        self.paragraphs = vec![paragraph.to_string()];
    }

    pub(crate) fn apply_affiliate_template(
        &mut self,
        title: &str,
        text: &str,
        label: &str,
        disclosure: &str,
    ) {
        self.affiliate_title = title.to_string();
        self.affiliate_text = text.to_string();
        self.affiliate_label = label.to_string();
        self.affiliate_disclosure = disclosure.to_string();
    }

    pub(crate) fn clear_affiliate(&mut self) {
        self.affiliate_title.clear();
        self.affiliate_text.clear();
        self.affiliate_url.clear();
        self.affiliate_label.clear();
        self.affiliate_disclosure.clear();
    }

    pub fn with_subtitle(mut self, subtitle: String) -> Self {
        self.subtitle = subtitle;
        self
    }

    pub fn with_og_image(mut self, og_image: String) -> Self {
        self.og_image = og_image;
        self
    }

    pub fn with_affiliate(
        mut self,
        title: String,
        text: String,
        url: String,
        label: String,
        disclosure: String,
    ) -> Self {
        self.affiliate_title = title;
        self.affiliate_text = text;
        self.affiliate_url = url;
        self.affiliate_label = label;
        self.affiliate_disclosure = disclosure;
        self
    }
}
