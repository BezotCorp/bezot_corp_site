use std::io;

use serde::{Deserialize, Serialize};

use crate::block_definitions::BlockDataset;
use crate::card_item_field::CardItemField;
use crate::errors::invalid_input;
use crate::locale::Locale;
use crate::page_block_field::PageBlockField;
use crate::page_block_kind::PageBlockKind;
use crate::page_field::PageField;
use crate::page_locale_editor::PageLocaleEditor;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PageEditorState {
    id: String,
    fr: PageLocaleEditor,
    en: PageLocaleEditor,
}

impl PageEditorState {
    pub fn new(id: String, fr: PageLocaleEditor, en: PageLocaleEditor) -> Self {
        Self { id, fr, en }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn locale(&self, locale: Locale) -> &PageLocaleEditor {
        match locale {
            Locale::French => &self.fr,
            Locale::English => &self.en,
        }
    }

    pub fn has_published_locale(&self) -> bool {
        self.fr.is_published() || self.en.is_published()
    }

    pub fn change_id(&mut self, id: String) {
        self.id = id;
    }

    pub fn publish(&mut self) {
        self.fr.publish();
        self.en.publish();
    }

    pub fn mark_draft(&mut self, locale: Locale) {
        self.locale_mut(locale).mark_draft();
    }

    pub fn publish_locale(&mut self, locale: Locale) {
        self.locale_mut(locale).publish();
    }

    pub fn change_field(&mut self, locale: Locale, field: PageField, value: String) {
        self.locale_mut(locale).change(field, value);
    }

    pub fn add_block(&mut self, locale: Locale, kind: PageBlockKind) {
        self.locale_mut(locale).add_block(kind);
    }

    pub fn remove_block(&mut self, locale: Locale, index: usize) {
        self.locale_mut(locale).remove_block(index);
    }

    pub fn move_block_up(&mut self, locale: Locale, index: usize) {
        self.locale_mut(locale).move_block_up(index);
    }

    pub fn move_block_down(&mut self, locale: Locale, index: usize) {
        self.locale_mut(locale).move_block_down(index);
    }

    pub fn change_block_text(
        &mut self,
        locale: Locale,
        index: usize,
        field: PageBlockField,
        value: String,
    ) {
        self.locale_mut(locale)
            .change_block_text(index, field, value);
    }

    pub fn change_block_number(
        &mut self,
        locale: Locale,
        index: usize,
        field: PageBlockField,
        value: &str,
    ) {
        self.locale_mut(locale)
            .change_block_number(index, field, value);
    }

    pub fn toggle_block_flag(&mut self, locale: Locale, index: usize, field: PageBlockField) {
        self.locale_mut(locale).toggle_block_flag(index, field);
    }

    pub fn add_card(&mut self, locale: Locale, index: usize) {
        self.locale_mut(locale).add_card(index);
    }

    pub fn remove_card(&mut self, locale: Locale, index: usize, card_index: usize) {
        self.locale_mut(locale).remove_card(index, card_index);
    }

    pub fn change_card(
        &mut self,
        locale: Locale,
        index: usize,
        card_index: usize,
        field: CardItemField,
        value: String,
    ) {
        self.locale_mut(locale)
            .change_card(index, card_index, field, value);
    }

    pub fn validate(&self, dataset: &BlockDataset) -> io::Result<()> {
        let valid_id = !self.id.is_empty()
            && self.id.chars().all(|character| {
                character.is_ascii_lowercase() || character.is_ascii_digit() || character == '-'
            });

        if !valid_id {
            return Err(invalid_input(
                "L’identifiant de page doit contenir uniquement des lettres minuscules, des chiffres et des tirets",
            ));
        }

        self.fr.validate("français", dataset)?;
        self.en.validate("anglais", dataset)
    }

    fn locale_mut(&mut self, locale: Locale) -> &mut PageLocaleEditor {
        match locale {
            Locale::French => &mut self.fr,
            Locale::English => &mut self.en,
        }
    }
}

impl Default for PageEditorState {
    fn default() -> Self {
        Self::new(
            String::new(),
            PageLocaleEditor::french_default(),
            PageLocaleEditor::english_default(),
        )
    }
}
