use std::collections::BTreeMap;

use serde::Serialize;

use bezotcorp_site_common::{Locale, PageBlock, PostEditorState};

#[derive(Debug, Serialize)]
pub(crate) struct PostDocument {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    status: String,
    author: String,
    #[serde(rename = "publishedAt")]
    published_at: String,
    #[serde(rename = "updatedAt")]
    updated_at: String,
    pub(crate) locales: BTreeMap<String, PostLocaleDocument>,
}

#[derive(Debug, Serialize)]
pub(crate) struct PostLocaleDocument {
    slug: String,
    seo: PostSeoDocument,
    /// The same block model the page editor and the dataset validation use.
    pub(crate) blocks: Vec<PageBlock>,
}

#[derive(Debug, Serialize)]
struct PostSeoDocument {
    title: String,
    description: String,
    #[serde(rename = "ogTitle")]
    og_title: String,
    #[serde(rename = "ogDescription")]
    og_description: String,
    #[serde(rename = "ogImage")]
    og_image: String,
}

impl From<&PostEditorState> for PostDocument {
    fn from(editor: &PostEditorState) -> Self {
        let fr = editor.locale(Locale::French);
        let en = editor.locale(Locale::English);
        let mut locales = BTreeMap::new();
        locales.insert(
            bezotcorp_site_common::FRENCH_LOCALE.to_string(),
            PostLocaleDocument::new(
                fr.slug().to_string(),
                fr.title().to_string(),
                fr.description().to_string(),
                fr,
            ),
        );
        locales.insert(
            bezotcorp_site_common::ENGLISH_LOCALE.to_string(),
            PostLocaleDocument::new(
                en.slug().to_string(),
                en.title().to_string(),
                en.description().to_string(),
                en,
            ),
        );

        Self {
            id: editor.id().to_string(),
            kind: post_kind(editor.id()),
            status: editor.status().to_string(),
            author: editor.author().to_string(),
            published_at: editor.date().to_string(),
            updated_at: editor.date().to_string(),
            locales,
        }
    }
}

impl PostLocaleDocument {
    fn new(
        slug: String,
        title: String,
        description: String,
        editor: &bezotcorp_site_common::PostLocaleEditor,
    ) -> Self {
        let mut blocks = vec![PageBlock::Hero {
            title: title.clone(),
            subtitle: hero_subtitle(editor),
        }];

        blocks.extend(
            editor
                .paragraphs()
                .iter()
                .map(|paragraph| PageBlock::Paragraph {
                    text: paragraph.clone(),
                }),
        );

        if editor.has_affiliate() {
            blocks.push(PageBlock::AffiliateCallout {
                title: editor.affiliate_title().to_string(),
                text: editor.affiliate_text().to_string(),
                url: editor.affiliate_url().to_string(),
                label: editor.affiliate_label().to_string(),
                disclosure: editor.affiliate_disclosure().to_string(),
            });
        }

        Self {
            slug,
            seo: PostSeoDocument {
                title: title.clone(),
                description: description.clone(),
                og_title: title.clone(),
                og_description: description,
                og_image: og_image(editor),
            },
            blocks,
        }
    }
}

/// Falls back to the generic placeholder only when the editor did not set
/// one, the same way hero_subtitle does.
fn og_image(editor: &bezotcorp_site_common::PostLocaleEditor) -> String {
    if editor.og_image().trim().is_empty() {
        "/og/bezotcorp-default.png".to_string()
    } else {
        editor.og_image().to_string()
    }
}

/// "ai-editorial-"-prefixed ids are "Édito IA" pieces: mark them as such on
/// disk too, not just in the id and the visible title/subtitle disclosure.
fn post_kind(id: &str) -> String {
    if id.starts_with("ai-editorial-") {
        "ai_editorial".to_string()
    } else {
        "editorial".to_string()
    }
}

/// Falls back to a generic studio disclosure only when the editor did not
/// set one — e.g. AI-generated drafts set an honest "written by AI, reviewed
/// by BezotCorp" subtitle here instead of inheriting this placeholder.
fn hero_subtitle(editor: &bezotcorp_site_common::PostLocaleEditor) -> String {
    if editor.subtitle().trim().is_empty() {
        "Édité depuis BezotCorp Project Studio.".to_string()
    } else {
        editor.subtitle().to_string()
    }
}
