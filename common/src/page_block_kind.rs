use crate::page_block::PageBlock;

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
