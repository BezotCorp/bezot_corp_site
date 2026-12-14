use std::collections::BTreeMap;

use serde::Serialize;

use bezotcorp_site_common::{PageBlock, PageEditorState, PageLocaleEditor};

#[derive(Debug, Serialize)]
pub(crate) struct PageIndexDocument {
    locales: BTreeMap<String, PageLocaleIndexDocument>,
}

#[derive(Debug, Serialize)]
struct PageLocaleIndexDocument {
    status: String,
    #[serde(rename = "updatedAt")]
    updated_at: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct PageLocaleContentDocument {
    slug: String,
    seo: PageSeoDocument,
    blocks: Vec<PageBlock>,
}

#[derive(Debug, Serialize)]
struct PageSeoDocument {
    title: String,
    description: String,
    robots: String,
    #[serde(rename = "ogTitle")]
    og_title: String,
    #[serde(rename = "ogDescription")]
    og_description: String,
    #[serde(rename = "ogImage")]
    og_image: String,
}

impl From<&PageEditorState> for PageIndexDocument {
    fn from(editor: &PageEditorState) -> Self {
        let mut locales = BTreeMap::new();
        locales.insert(
            bezotcorp_site_common::FRENCH_LOCALE.to_string(),
            PageLocaleIndexDocument::from(&editor.fr),
        );
        locales.insert(
            bezotcorp_site_common::ENGLISH_LOCALE.to_string(),
            PageLocaleIndexDocument::from(&editor.en),
        );

        Self { locales }
    }
}

impl From<&PageLocaleEditor> for PageLocaleIndexDocument {
    fn from(editor: &PageLocaleEditor) -> Self {
        Self {
            status: editor.status.clone(),
            updated_at: editor.updated_at.clone(),
        }
    }
}

impl From<&PageLocaleEditor> for PageLocaleContentDocument {
    fn from(editor: &PageLocaleEditor) -> Self {
        Self {
            slug: editor.slug.clone(),
            seo: PageSeoDocument {
                title: editor.title.clone(),
                description: editor.description.clone(),
                robots: editor.robots.clone(),
                og_title: editor.og_title.clone(),
                og_description: editor.og_description.clone(),
                og_image: editor.og_image.clone(),
            },
            blocks: editor.blocks.clone(),
        }
    }
}
