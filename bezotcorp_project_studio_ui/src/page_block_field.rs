use bezotcorp_site_common::PageBlock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PageBlockField {
    Title,
    Subtitle,
    Text,
    Email,
    Label,
    Url,
    Disclosure,
    Tool,
    Install,
    LinkUrl,
    LinkLabel,
    DocLabel,
    FullLabel,
    VersionsOnly,
    Limit,
    Page,
    ShowDescription,
    ShowAuthor,
    ShowDate,
    HidePagination,
}

pub(crate) fn text_field_mut(block: &mut PageBlock, field: PageBlockField) -> Option<&mut String> {
    match (block, field) {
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
        (PageBlock::ToolRelease { link_label, .. }, PageBlockField::LinkLabel) => Some(link_label),
        (PageBlock::ToolRelease { doc_label, .. }, PageBlockField::DocLabel) => Some(doc_label),
        (PageBlock::ToolChangelog { full_label, .. }, PageBlockField::FullLabel) => {
            Some(full_label)
        }
        (PageBlock::ToolChangelog { title, .. }, PageBlockField::Title) => Some(title),
        (PageBlock::ToolChangelog { tool, .. }, PageBlockField::Tool) => Some(tool),
        _ => None,
    }
}

pub(crate) fn number_field_mut(
    block: &mut PageBlock,
    field: PageBlockField,
) -> Option<&mut Option<u32>> {
    match (block, field) {
        (PageBlock::PostList { limit, .. }, PageBlockField::Limit) => Some(limit),
        (PageBlock::PostList { page, .. }, PageBlockField::Page) => Some(page),
        (PageBlock::ToolChangelog { limit, .. }, PageBlockField::Limit) => Some(limit),
        _ => None,
    }
}

pub(crate) fn flag_mut(block: &mut PageBlock, field: PageBlockField) -> Option<&mut bool> {
    match (block, field) {
        (
            PageBlock::PostList {
                show_description, ..
            },
            PageBlockField::ShowDescription,
        ) => Some(show_description),
        (PageBlock::PostList { show_author, .. }, PageBlockField::ShowAuthor) => Some(show_author),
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
