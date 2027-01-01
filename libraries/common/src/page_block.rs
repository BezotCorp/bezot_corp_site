use serde::{Deserialize, Serialize};

use crate::card_item::CardItem;
use crate::card_item_field::CardItemField;
use crate::page_block_field::PageBlockField;
use crate::page_block_kind::PageBlockKind;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", content = "props", rename_all = "snake_case")]
pub enum PageBlock {
    Hero {
        title: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        subtitle: String,
    },
    Paragraph {
        text: String,
    },
    MailLink {
        email: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        label: String,
    },
    CardGrid {
        items: Vec<CardItem>,
    },
    AffiliateCallout {
        title: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        text: String,
        url: String,
        label: String,
        disclosure: String,
    },
    PostList {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        limit: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        page: Option<u32>,
        #[serde(default, rename = "showDescription", skip_serializing_if = "is_false")]
        show_description: bool,
        #[serde(default, rename = "showAuthor", skip_serializing_if = "is_false")]
        show_author: bool,
        #[serde(default, rename = "showDate", skip_serializing_if = "is_false")]
        show_date: bool,
        #[serde(default, rename = "hidePagination", skip_serializing_if = "is_false")]
        hide_pagination: bool,
    },
    ToolRelease {
        title: String,
        tool: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        install: String,
        #[serde(default, rename = "linkUrl", skip_serializing_if = "String::is_empty")]
        link_url: String,
        #[serde(
            default,
            rename = "linkLabel",
            skip_serializing_if = "String::is_empty"
        )]
        link_label: String,
        /// Label of an optional link to the repository README.
        #[serde(default, rename = "docLabel", skip_serializing_if = "String::is_empty")]
        doc_label: String,
    },
    ToolChangelog {
        title: String,
        tool: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        limit: Option<u32>,
        /// Lists versions and dates only (no release notes), for pages whose
        /// language differs from the English changelog.
        #[serde(default, rename = "versionsOnly", skip_serializing_if = "is_false")]
        versions_only: bool,
        /// Label of an optional link to the full CHANGELOG.md.
        #[serde(
            default,
            rename = "fullLabel",
            skip_serializing_if = "String::is_empty"
        )]
        full_label: String,
    },
}

fn is_false(value: &bool) -> bool {
    !*value
}

impl PageBlock {
    pub fn kind(&self) -> PageBlockKind {
        match self {
            Self::Hero { .. } => PageBlockKind::Hero,
            Self::Paragraph { .. } => PageBlockKind::Paragraph,
            Self::MailLink { .. } => PageBlockKind::MailLink,
            Self::CardGrid { .. } => PageBlockKind::CardGrid,
            Self::AffiliateCallout { .. } => PageBlockKind::AffiliateCallout,
            Self::PostList { .. } => PageBlockKind::PostList,
            Self::ToolRelease { .. } => PageBlockKind::ToolRelease,
            Self::ToolChangelog { .. } => PageBlockKind::ToolChangelog,
        }
    }

    pub(crate) fn change_text(&mut self, field: PageBlockField, value: String) {
        if let Some(target) = self.text_target(field) {
            *target = value;
        }
    }

    /// A value that is not a number clears the field.
    pub(crate) fn change_number(&mut self, field: PageBlockField, value: &str) {
        if let Some(target) = self.number_target(field) {
            *target = value.trim().parse().ok();
        }
    }

    pub(crate) fn toggle(&mut self, field: PageBlockField) {
        if let Some(target) = self.flag_target(field) {
            *target = !*target;
        }
    }

    pub(crate) fn add_card(&mut self) {
        if let Self::CardGrid { items } = self {
            items.push(CardItem::default());
        }
    }

    pub(crate) fn remove_card(&mut self, index: usize) {
        if let Self::CardGrid { items } = self
            && index < items.len()
        {
            items.remove(index);
        }
    }

    pub(crate) fn change_card(&mut self, index: usize, field: CardItemField, value: String) {
        if let Self::CardGrid { items } = self
            && let Some(item) = items.get_mut(index)
        {
            item.change(field, value);
        }
    }

    fn text_target(&mut self, field: PageBlockField) -> Option<&mut String> {
        match (self, field) {
            (PageBlock::Hero { title, .. }, PageBlockField::Title) => Some(title),
            (PageBlock::Hero { subtitle, .. }, PageBlockField::Subtitle) => Some(subtitle),
            (PageBlock::Paragraph { text }, PageBlockField::Text) => Some(text),
            (PageBlock::MailLink { email, .. }, PageBlockField::Email) => Some(email),
            (PageBlock::MailLink { label, .. }, PageBlockField::Label) => Some(label),
            (PageBlock::AffiliateCallout { title, .. }, PageBlockField::Title) => Some(title),
            (PageBlock::AffiliateCallout { text, .. }, PageBlockField::Text) => Some(text),
            (PageBlock::AffiliateCallout { url, .. }, PageBlockField::Url) => Some(url),
            (PageBlock::AffiliateCallout { label, .. }, PageBlockField::Label) => Some(label),
            (PageBlock::AffiliateCallout { disclosure, .. }, PageBlockField::Disclosure) => {
                Some(disclosure)
            }
            (PageBlock::ToolRelease { title, .. }, PageBlockField::Title) => Some(title),
            (PageBlock::ToolRelease { tool, .. }, PageBlockField::Tool) => Some(tool),
            (PageBlock::ToolRelease { install, .. }, PageBlockField::Install) => Some(install),
            (PageBlock::ToolRelease { link_url, .. }, PageBlockField::LinkUrl) => Some(link_url),
            (PageBlock::ToolRelease { link_label, .. }, PageBlockField::LinkLabel) => {
                Some(link_label)
            }
            (PageBlock::ToolRelease { doc_label, .. }, PageBlockField::DocLabel) => Some(doc_label),
            (PageBlock::ToolChangelog { full_label, .. }, PageBlockField::FullLabel) => {
                Some(full_label)
            }
            (PageBlock::ToolChangelog { title, .. }, PageBlockField::Title) => Some(title),
            (PageBlock::ToolChangelog { tool, .. }, PageBlockField::Tool) => Some(tool),
            _ => None,
        }
    }

    fn number_target(&mut self, field: PageBlockField) -> Option<&mut Option<u32>> {
        match (self, field) {
            (PageBlock::PostList { limit, .. }, PageBlockField::Limit) => Some(limit),
            (PageBlock::PostList { page, .. }, PageBlockField::Page) => Some(page),
            (PageBlock::ToolChangelog { limit, .. }, PageBlockField::Limit) => Some(limit),
            _ => None,
        }
    }

    fn flag_target(&mut self, field: PageBlockField) -> Option<&mut bool> {
        match (self, field) {
            (
                PageBlock::PostList {
                    show_description, ..
                },
                PageBlockField::ShowDescription,
            ) => Some(show_description),
            (PageBlock::PostList { show_author, .. }, PageBlockField::ShowAuthor) => {
                Some(show_author)
            }
            (PageBlock::PostList { show_date, .. }, PageBlockField::ShowDate) => Some(show_date),
            (
                PageBlock::PostList {
                    hide_pagination, ..
                },
                PageBlockField::HidePagination,
            ) => Some(hide_pagination),
            (PageBlock::ToolChangelog { versions_only, .. }, PageBlockField::VersionsOnly) => {
                Some(versions_only)
            }
            _ => None,
        }
    }
}
