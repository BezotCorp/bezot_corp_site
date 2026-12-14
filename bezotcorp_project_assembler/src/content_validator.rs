use std::{collections::BTreeSet, error, io};

use bezotcorp_site_common::validate_blocks;
use serde_json::{Map, Value};

use crate::{
    asserts::{assert_non_empty_string, assert_safe_relative_path, assert_status},
    block_definition::BlockDataset,
};
use crate::{content_reader::ContentModel, string_operations::string_field};

pub(crate) fn validate_content_model(
    content: &ContentModel,
    block_dataset: &BlockDataset,
) -> io::Result<()> {
    let site = required_object(&content.site, "website metadata")?;
    required_string(site, "name", "website metadata")?;
    required_string(site, "baseUrl", "website metadata")?;
    required_string(site, "defaultOgImage", "website metadata")?;
    let default_locale = required_string(site, "defaultLocale", "website metadata")?;
    let locales = required_string_array(site.get("locales"), "website metadata locales")?;

    if locales.is_empty() {
        return Err(invalid_data_message(
            "website metadata locales must not be empty",
        ));
    }

    let locale_set: BTreeSet<&str> = locales.iter().copied().collect();
    if locale_set.len() != locales.len() {
        return Err(invalid_data_message(
            "website metadata locales must be unique",
        ));
    }

    if !locale_set.contains(default_locale) {
        return Err(invalid_data_message(format!(
            "default locale \"{default_locale}\" is not listed in website metadata locales"
        )));
    }

    validate_localized_texts(site, &locales)?;

    let mut entry_ids = BTreeSet::new();
    let mut routes = BTreeSet::new();

    for page in &content.pages {
        validate_entry(
            page,
            "page",
            &locale_set,
            block_dataset,
            &mut entry_ids,
            &mut routes,
        )?;
    }

    for post in &content.posts {
        validate_entry(
            post,
            "post",
            &locale_set,
            block_dataset,
            &mut entry_ids,
            &mut routes,
        )?;
    }

    validate_redirects(&content.redirects)?;
    validate_gone_routes(&content.gone)?;
    let tool_ids = validate_versions(&content.versions)?;
    validate_tool_references(content, &tool_ids)?;

    Ok(())
}

/// Every locale must provide the few texts the final-site generation writes
/// itself (breadcrumb root label, feed description), so none is hard-coded.
fn validate_localized_texts(site: &Map<String, Value>, locales: &[&str]) -> io::Result<()> {
    let texts = site
        .get("localizedTexts")
        .and_then(Value::as_object)
        .ok_or_else(|| invalid_data_message("website metadata localizedTexts must be an object"))?;

    for locale in locales {
        let label = format!("website metadata localizedTexts \"{locale}\"");
        let locale_texts = texts
            .get(*locale)
            .ok_or_else(|| invalid_data_message(format!("{label} is missing")))?;
        let locale_texts = required_object(locale_texts, &label)?;

        for field in ["homeLabel", "feedDescription"] {
            required_string(locale_texts, field, &label)?;
        }
    }

    Ok(())
}

fn validate_versions(value: &Value) -> io::Result<BTreeSet<String>> {
    let tools = value
        .get("tools")
        .and_then(Value::as_object)
        .ok_or_else(|| invalid_data_message("versions.tools must be an object"))?;

    for (tool_id, tool) in tools {
        let label = format!("versions tool \"{tool_id}\"");
        let tool = required_object(tool, &label)?;
        required_string(tool, "repository", &label)?;
        required_string(tool, "version", &label)?;

        let releases = tool
            .get("changelog")
            .and_then(Value::as_array)
            .ok_or_else(|| invalid_data_message(format!("{label}.changelog must be an array")))?;

        for (index, release) in releases.iter().enumerate() {
            let release_label = format!("{label} changelog {index}");
            let release = required_object(release, &release_label)?;
            required_string(release, "version", &release_label)?;
            required_string(release, "date", &release_label)?;

            let sections = release
                .get("sections")
                .and_then(Value::as_array)
                .ok_or_else(|| {
                    invalid_data_message(format!("{release_label}.sections must be an array"))
                })?;

            for section in sections {
                let section = required_object(section, &release_label)?;
                required_string(section, "title", &release_label)?;
                let items = section
                    .get("items")
                    .and_then(Value::as_array)
                    .ok_or_else(|| {
                        invalid_data_message(format!("{release_label} items must be an array"))
                    })?;

                for item in items {
                    required_string(
                        required_object(item, &release_label)?,
                        "text",
                        &release_label,
                    )?;
                }
            }
        }
    }

    Ok(tools.keys().cloned().collect())
}

fn validate_tool_references(content: &ContentModel, tool_ids: &BTreeSet<String>) -> io::Result<()> {
    for entry in &content.pages {
        let entry_id = entry.get("id").and_then(Value::as_str).unwrap_or("?");
        let Some(locales) = entry.get("locales").and_then(Value::as_object) else {
            continue;
        };

        for (locale, localized) in locales {
            let Some(blocks) = localized.get("blocks").and_then(Value::as_array) else {
                continue;
            };

            for block in blocks {
                let props = block.get("props");
                let block_type = block.get("type").and_then(Value::as_str).unwrap_or("");

                let referenced: Vec<&str> = match block_type {
                    "tool_release" | "tool_changelog" => props
                        .and_then(|props| props.get("tool"))
                        .and_then(Value::as_str)
                        .into_iter()
                        .collect(),
                    "card_grid" => props
                        .and_then(|props| props.get("items"))
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .filter_map(|item| item.get("tool").and_then(Value::as_str))
                        .collect(),
                    _ => Vec::new(),
                };

                for tool in referenced {
                    if !tool_ids.contains(tool) {
                        return Err(invalid_data_message(format!(
                            "page \"{entry_id}\" locale \"{locale}\" references unknown tool \"{tool}\""
                        )));
                    }
                }
            }
        }
    }

    Ok(())
}

fn validate_entry(
    entry: &Value,
    kind: &str,
    known_locales: &BTreeSet<&str>,
    block_dataset: &BlockDataset,
    entry_ids: &mut BTreeSet<String>,
    routes: &mut BTreeSet<String>,
) -> io::Result<()> {
    let object = required_object(entry, kind)?;
    let id = required_string(object, "id", kind)?;

    if !entry_ids.insert(id.to_string()) {
        return Err(invalid_data_message(format!(
            "duplicate content entry id \"{id}\""
        )));
    }

    let locales = object
        .get("locales")
        .and_then(Value::as_object)
        .ok_or_else(|| {
            invalid_data_message(format!("{kind} \"{id}\" locales must be an object"))
        })?;

    if locales.is_empty() {
        return Err(invalid_data_message(format!(
            "{kind} \"{id}\" must define at least one locale"
        )));
    }

    if kind == "page"
        && !locales
            .values()
            .any(|locale| locale.get("status").and_then(Value::as_str) == Some("published"))
    {
        return Err(invalid_data_message(format!(
            "page \"{id}\" must declare at least one published locale or be removed from pages/index.json"
        )));
    }

    for (locale, localized_content) in locales {
        if !known_locales.contains(locale.as_str()) {
            return Err(invalid_data_message(format!(
                "{kind} \"{id}\" uses unknown locale \"{locale}\""
            )));
        }

        let label = format!("{kind} \"{id}\" locale \"{locale}\"");
        let localized = required_object(localized_content, &label)?;
        let slug = required_string(localized, "slug", &label)?;
        validate_seo(localized.get("seo"), &label)?;
        validate_blocks(localized.get("blocks"), &label, block_dataset)?;

        let route = if slug.is_empty() {
            format!("/{locale}/")
        } else {
            format!("/{locale}/{}/", slug.trim_matches('/'))
        };

        if !routes.insert(route.clone()) {
            return Err(invalid_data_message(format!(
                "duplicate published route \"{route}\""
            )));
        }
    }

    Ok(())
}

fn validate_seo(value: Option<&Value>, entry_label: &str) -> io::Result<()> {
    let label = format!("{entry_label} seo");
    let seo = value
        .and_then(Value::as_object)
        .ok_or_else(|| invalid_data_message(format!("{label} must be an object")))?;

    for field in ["title", "ogTitle"] {
        required_string(seo, field, &label)?;
    }

    for field in ["description", "robots", "ogDescription", "ogImage"] {
        if let Some(value) = seo.get(field)
            && !value.is_string()
        {
            return Err(invalid_data_message(format!(
                "{label}.{field} must be a string"
            )));
        }
    }

    Ok(())
}

fn validate_redirects(value: &Value) -> io::Result<()> {
    let redirects = value
        .as_array()
        .ok_or_else(|| invalid_data_message("redirects must be an array"))?;

    for (index, redirect) in redirects.iter().enumerate() {
        let label = format!("redirect {index}");
        let redirect = required_object(redirect, &label)?;
        required_string(redirect, "from", &label)?;
        required_string(redirect, "to", &label)?;
        let status = redirect.get("status").and_then(Value::as_u64);
        if !matches!(status, Some(301 | 302 | 307 | 308)) {
            return Err(invalid_data_message(format!(
                "{label} has an invalid HTTP status"
            )));
        }
    }

    Ok(())
}

fn validate_gone_routes(value: &Value) -> io::Result<()> {
    let routes = value
        .as_array()
        .ok_or_else(|| invalid_data_message("gone routes must be an array"))?;

    if routes.iter().all(Value::is_string) {
        Ok(())
    } else {
        Err(invalid_data_message(
            "gone routes must contain only strings",
        ))
    }
}

fn required_object<'a>(value: &'a Value, label: &str) -> io::Result<&'a Map<String, Value>> {
    value
        .as_object()
        .ok_or_else(|| invalid_data_message(format!("{label} must be an object")))
}

fn required_string<'a>(
    object: &'a Map<String, Value>,
    field: &str,
    label: &str,
) -> io::Result<&'a str> {
    object
        .get(field)
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty() || field == "slug")
        .ok_or_else(|| invalid_data_message(format!("{label}.{field} must be a string")))
}

fn required_string_array<'a>(value: Option<&'a Value>, label: &str) -> io::Result<Vec<&'a str>> {
    value
        .and_then(Value::as_array)
        .ok_or_else(|| invalid_data_message(format!("{label} must be an array")))?
        .iter()
        .map(|value| {
            value
                .as_str()
                .filter(|value| !value.is_empty())
                .ok_or_else(|| {
                    invalid_data_message(format!("{label} must contain non-empty strings"))
                })
        })
        .collect()
}

pub(crate) fn invalid_data_message(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

pub(crate) fn invalid_data<E>(error: E) -> io::Error
where
    E: error::Error + Send + Sync + 'static,
{
    io::Error::new(io::ErrorKind::InvalidData, error)
}

pub(crate) fn validate_section(section: &Map<String, Value>, label: &str) -> io::Result<()> {
    assert_status(section.get("status"), &["enabled", "disabled"], label)?;
    assert_safe_relative_path(
        string_field(section, "indexPath")?,
        &format!("{label}.indexPath"),
    )?;

    if label == "sections.pages" {
        assert_non_empty_string(section.get("homePageId"), "sections.pages.homePageId")?;
    }

    if label == "sections.blog" {
        assert_non_empty_string(section.get("entryPageId"), "sections.blog.entryPageId")?;
    }

    Ok(())
}
