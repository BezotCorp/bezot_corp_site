use serde::{Deserialize, Serialize};

use crate::card_item_field::CardItemField;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct CardItem {
    title: String,
    text: String,
    /// Optional id of a tool in `versions.json`; shows its latest version.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    tool: String,
    /// Optional link; turns the card title into a link.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    href: String,
}

impl CardItem {
    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn tool(&self) -> &str {
        &self.tool
    }

    pub fn href(&self) -> &str {
        &self.href
    }

    pub(crate) fn change(&mut self, field: CardItemField, value: String) {
        let target = match field {
            CardItemField::Title => &mut self.title,
            CardItemField::Text => &mut self.text,
            CardItemField::Tool => &mut self.tool,
            CardItemField::Href => &mut self.href,
        };

        *target = value;
    }
}
