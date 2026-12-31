use std::io;
use std::path::Path;

use bezotcorp_site_common::invalid_data;
use bezotcorp_site_filesystem::{Directory, RelativePath, Json, File};
use serde_json::Value;

use bezotcorp_site_common::Locale;
use crate::gone_route_writer::record_gone_route;
use crate::post_reader::load_post_editor;

pub(crate) fn delete_post(project_root: &Path, post_id: &str) -> io::Result<()> {
    let editor = load_post_editor(project_root, post_id)?;

    let project = Directory::open(project_root)?;
    let post_relative_path = format!("posts/{}/{}.json", editor.date(), editor.id());
    let post_path = RelativePath::new(format!("content/blog/{post_relative_path}"))?;

    File::remove(&project, &post_path)?;
    remove_from_blog_index(
        &project,
        &RelativePath::new("content/blog/index.json")?,
        &post_relative_path,
    )?;

    if editor.status() == "published" {
        record_gone_route(
            project_root,
            bezotcorp_site_common::FRENCH_LOCALE,
            editor.locale(Locale::French).slug(),
        )?;
        record_gone_route(
            project_root,
            bezotcorp_site_common::ENGLISH_LOCALE,
            editor.locale(Locale::English).slug(),
        )?;
    }

    Ok(())
}

fn remove_from_blog_index(
    project: &Directory,
    index_path: &RelativePath,
    post_relative_path: &str,
) -> io::Result<()> {
    let mut index: Value = Json::read(&project, index_path)?;
    let post_paths = index
        .get_mut("postPaths")
        .and_then(Value::as_array_mut)
        .ok_or_else(|| invalid_data("content/blog/index.json postPaths must be an array"))?;

    post_paths.retain(|path| path.as_str() != Some(post_relative_path));

    Json::write(&project, index_path, &index)?;

    Ok(())
}
