use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct CardItem {
    pub title: String,
    pub text: String,
    /// Optional id of a tool in `versions.json`; shows its latest version.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub tool: String,
    /// Optional link; turns the card title into a link.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub href: String,
}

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
        #[serde(default, rename = "linkLabel", skip_serializing_if = "String::is_empty")]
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
        #[serde(default, rename = "fullLabel", skip_serializing_if = "String::is_empty")]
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageBlockKind {
    Hero,
    Paragraph,
    MailLink,
    CardGrid,
    AffiliateCallout,
    PostList,
    ToolRelease,
    ToolChangelog,
}

impl PageBlockKind {
    pub const ALL: [PageBlockKind; 8] = [
        Self::Hero,
        Self::Paragraph,
        Self::MailLink,
        Self::CardGrid,
        Self::AffiliateCallout,
        Self::PostList,
        Self::ToolRelease,
        Self::ToolChangelog,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Hero => "Introduction (hero)",
            Self::Paragraph => "Paragraphe",
            Self::MailLink => "Lien email",
            Self::CardGrid => "Grille de cartes",
            Self::AffiliateCallout => "Encart affilié",
            Self::PostList => "Liste d’articles",
            Self::ToolRelease => "Version d’un outil",
            Self::ToolChangelog => "Changelog d’un outil",
        }
    }

    pub fn new_block(self) -> PageBlock {
        match self {
            Self::Hero => PageBlock::Hero {
                title: String::new(),
                subtitle: String::new(),
            },
            Self::Paragraph => PageBlock::Paragraph {
                text: String::new(),
            },
            Self::MailLink => PageBlock::MailLink {
                email: String::new(),
                label: String::new(),
            },
            Self::CardGrid => PageBlock::CardGrid { items: Vec::new() },
            Self::AffiliateCallout => PageBlock::AffiliateCallout {
                title: String::new(),
                text: String::new(),
                url: String::new(),
                label: String::new(),
                disclosure: String::new(),
            },
            Self::PostList => PageBlock::PostList {
                limit: None,
                page: None,
                show_description: false,
                show_author: false,
                show_date: false,
                hide_pagination: false,
            },
            Self::ToolRelease => PageBlock::ToolRelease {
                title: String::new(),
                tool: String::new(),
                install: String::new(),
                link_url: String::new(),
                link_label: String::new(),
                doc_label: String::new(),
            },
            Self::ToolChangelog => PageBlock::ToolChangelog {
                title: String::new(),
                tool: String::new(),
                limit: None,
                versions_only: false,
                full_label: String::new(),
            },
        }
    }
}
