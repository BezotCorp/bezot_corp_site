use std::io;
use std::path::Path;

use bezotcorp_site_common::invalid_data;
use bezotcorp_site_filesystem::{Directory, RelativePath, Json};
use serde_json::Value;

/// Records a route as intentionally gone (HTTP 410) so a deleted piece of
/// published content leaves a clean, deliberate signal instead of turning
/// into an unexplained 404.
pub(crate) fn record_gone_route(project_root: &Path, locale: &str, slug: &str) -> io::Result<()> {
    if slug.trim().is_empty() {
        return Ok(());
    }

    let project = Directory::open(project_root)?;
    let gone_path = RelativePath::new("content/gone-routes.json")?;
    let mut gone: Value = Json::read(&project, &gone_path)?;
    let routes = gone
        .as_array_mut()
        .ok_or_else(|| invalid_data("content/gone-routes.json must be an array"))?;

    let route = format!("/{locale}/{slug}");
    let already_recorded = routes
        .iter()
        .any(|value| value.as_str() == Some(route.as_str()));

    if !already_recorded {
        routes.push(Value::String(route));
        Json::write(&project, &gone_path, &gone)?;
    }

    Ok(())
}
