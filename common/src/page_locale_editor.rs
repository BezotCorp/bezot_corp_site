use std::io;

use serde::{Deserialize, Serialize};

use crate::block_definitions::BlockDataset;
use crate::card_item_field::CardItemField;
use crate::current_date::today_yyyy_mm_dd;
use crate::errors::{invalid_data, invalid_input};
use crate::page_block::PageBlock;
use crate::page_block_field::PageBlockField;
use crate::page_block_kind::PageBlockKind;
use crate::page_field::PageField;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PageLocaleEditor {
    status: String,
    updated_at: String,
    slug: String,
    title: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    robots: String,
    #[serde(default)]
    og_title: String,
    #[serde(default)]
    og_description: String,
    #[serde(default)]
    og_image: String,
    blocks: Vec<PageBlock>,
}

impl PageLocaleEditor {
    pub fn new(
        status: String,
        updated_at: String,
        slug: String,
        title: String,
        blocks: Vec<PageBlock>,
    ) -> Self {
        Self {
            status,
            updated_at,
            slug,
            title,
            description: String::new(),
            robots: String::new(),
            og_title: String::new(),
            og_description: String::new(),
            og_image: String::new(),
            blocks,
        }
    }

    pub fn with_seo(mut self, description: String, robots: String) -> Self {
        self.description = description;
        self.robots = robots;
        self
    }

    pub fn with_open_graph(mut self, title: String, description: String, image: String) -> Self {
        self.og_title = title;
        self.og_description = description;
        self.og_image = image;
        self
    }

    pub fn status(&self) -> &str {
        &self.status
    }

    pub fn updated_at(&self) -> &str {
        &self.updated_at
    }

    pub fn slug(&self) -> &str {
        &self.slug
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn description(&self) -> &str {
        &self.description
    }

    pub fn robots(&self) -> &str {
        &self.robots
    }

    pub fn og_title(&self) -> &str {
        &self.og_title
    }

    pub fn og_description(&self) -> &str {
        &self.og_description
    }

    pub fn og_image(&self) -> &str {
        &self.og_image
    }

    pub fn blocks(&self) -> &[PageBlock] {
        &self.blocks
    }

    pub fn is_published(&self) -> bool {
        self.status == "published"
    }

    pub(crate) fn french_default() -> Self {
        Self::draft("Nouvelle page BezotCorp")
    }

    pub(crate) fn english_default() -> Self {
        Self::draft("New BezotCorp page")
    }

    fn draft(title: &str) -> Self {
        let hero = PageBlock::Hero {
            title: title.to_string(),
            subtitle: String::new(),
        };

        Self::new(
            "draft".to_string(),
            today_yyyy_mm_dd(),
            String::new(),
            title.to_string(),
            vec![hero],
        )
        .with_seo(String::new(), "index, follow".to_string())
        .with_open_graph(
            title.to_string(),
            String::new(),
            "/og/bezotcorp-default.png".to_string(),
        )
    }

    pub(crate) fn mark_draft(&mut self) {
        self.status = "draft".to_string();
    }

    pub(crate) fn publish(&mut self) {
        self.status = "published".to_string();
    }

    pub(crate) fn change(&mut self, field: PageField, value: String) {
        let target = match field {
            PageField::UpdatedAt => &mut self.updated_at,
            PageField::Slug => &mut self.slug,
            PageField::Title => &mut self.title,
            PageField::Description => &mut self.description,
            PageField::Robots => &mut self.robots,
            PageField::OgTitle => &mut self.og_title,
            PageField::OgDescription => &mut self.og_description,
            PageField::OgImage => &mut self.og_image,
        };

        *target = value;
    }

    pub(crate) fn add_block(&mut self, kind: PageBlockKind) {
        self.blocks.push(kind.new_block());
    }

    pub(crate) fn remove_block(&mut self, index: usize) {
        if index < self.blocks.len() {
            self.blocks.remove(index);
        }
    }

    pub(crate) fn move_block_up(&mut self, index: usize) {
        if index > 0 && index < self.blocks.len() {
            self.blocks.swap(index - 1, index);
        }
    }

    pub(crate) fn move_block_down(&mut self, index: usize) {
        if index + 1 < self.blocks.len() {
            self.blocks.swap(index, index + 1);
        }
    }

    pub(crate) fn change_block_text(&mut self, index: usize, field: PageBlockField, value: String) {
        if let Some(block) = self.blocks.get_mut(index) {
            block.change_text(field, value);
        }
    }

    pub(crate) fn change_block_number(&mut self, index: usize, field: PageBlockField, value: &str) {
        if let Some(block) = self.blocks.get_mut(index) {
            block.change_number(field, value);
        }
    }

    pub(crate) fn toggle_block_flag(&mut self, index: usize, field: PageBlockField) {
        if let Some(block) = self.blocks.get_mut(index) {
            block.toggle(field);
        }
    }

    pub(crate) fn add_card(&mut self, index: usize) {
        if let Some(block) = self.blocks.get_mut(index) {
            block.add_card();
        }
    }

    pub(crate) fn remove_card(&mut self, index: usize, card_index: usize) {
        if let Some(block) = self.blocks.get_mut(index) {
            block.remove_card(card_index);
        }
    }

    pub(crate) fn change_card(
        &mut self,
        index: usize,
        card_index: usize,
        field: CardItemField,
        value: String,
    ) {
        if let Some(block) = self.blocks.get_mut(index) {
            block.change_card(card_index, field, value);
        }
    }

    pub(crate) fn validate(&self, locale_label: &str, dataset: &BlockDataset) -> io::Result<()> {
        for (field_label, value) in [
            ("Le statut", &self.status),
            ("La date de mise à jour", &self.updated_at),
            ("Le titre SEO", &self.title),
        ] {
            if value.trim().is_empty() {
                return Err(invalid_input(format!(
                    "{field_label} ({locale_label}) est obligatoire"
                )));
            }
        }

        if self.blocks.is_empty() {
            return Err(invalid_input(format!(
                "La page doit contenir au moins un bloc ({locale_label})"
            )));
        }

        let blocks = serde_json::to_value(&self.blocks).map_err(invalid_data)?;

        dataset
            .validate_blocks(Some(&blocks), &format!("page ({locale_label})"))
            .map_err(|error| invalid_input(error.to_string()))
    }
}
