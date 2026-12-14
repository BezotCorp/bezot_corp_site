use std::{io, path::Path};

use bezotcorp_site_common::{ContentEntry, invalid_data};
use bezotcorp_site_filesystem::{Directory, RelativePath, Json};
use serde_json::Value;

use crate::{
    content_reader::required_string,
    localized_content_reader::{entry_status, localized_summary, read_page_locales},
};

pub(crate) fn read_content_entries(project_root: &Path) -> io::Result<Vec<ContentEntry>> {
    let project = Directory::open(project_root)?;
    let mut entries = read_pages(&project)?;
    entries.extend(read_posts(&project)?);
    Ok(entries)
}

fn read_pages(project: &Directory) -> io::Result<Vec<ContentEntry>> {
    let pages_index: Value = Json::read(&project, &RelativePath::new("content/pages/index.json")?)?;
    let page_ids = pages_index
        .get("pageIds")
        .and_then(Value::as_array)
        .ok_or_else(|| invalid_data("content/pages/index.json pageIds must be an array"))?;
    let mut entries = Vec::new();

    for page_id in page_ids {
        let page_id = page_id
            .as_str()
            .ok_or_else(|| invalid_data("page id must be a string"))?;
        let page_dir = RelativePath::new(format!("content/pages/{page_id}"))?;
        let page_index: Value =
            Json::read(&project, &page_dir.join(&RelativePath::new("index.json")?))?;
        let locales = read_page_locales(project, &page_dir, &page_index)?;

        entries.push(ContentEntry {
            kind: "page".to_string(),
            id: page_id.to_string(),
            status: entry_status(&locales),
            locales,
        });
    }

    Ok(entries)
}

fn read_posts(project: &Directory) -> io::Result<Vec<ContentEntry>> {
    let blog_index: Value = Json::read(&project, &RelativePath::new("content/blog/index.json")?)?;
    let post_paths = blog_index
        .get("postPaths")
        .and_then(Value::as_array)
        .ok_or_else(|| invalid_data("content/blog/index.json postPaths must be an array"))?;
    let mut entries = Vec::new();

    for post_path in post_paths {
        let post_path = post_path
            .as_str()
            .ok_or_else(|| invalid_data("post path must be a string"))?;
        let post: Value =
            Json::read(&project, &RelativePath::new(format!("content/blog/{post_path}"))?)?;
        let id = required_string(&post, "id")?;
        let status = required_string(&post, "status")?.to_string();
        let locales_object = post
            .get("locales")
            .and_then(Value::as_object)
            .ok_or_else(|| invalid_data("post locales must be an object"))?;
        let mut locales = Vec::new();

        for (locale, content) in locales_object {
            locales.push(localized_summary(locale, &post, content)?);
        }

        locales.sort_by(|left, right| left.locale.cmp(&right.locale));
        entries.push(ContentEntry {
            kind: "post".to_string(),
            id: id.to_string(),
            status,
            locales,
        });
    }

    Ok(entries)
}
