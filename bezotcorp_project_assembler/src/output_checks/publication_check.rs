use serde_json::Value;

use crate::{check_input::CheckInput, output_check::OutputCheck, site_context::text};

/// Published content has an output; unpublished content has none.
pub(crate) struct PublicationCheck;

impl OutputCheck for PublicationCheck {
    fn name(&self) -> &'static str {
        "Publication"
    }

    fn guarantees(&self) -> &'static [&'static str] {
        &[
            "page outputs match content page indexes",
            "blog post outputs match content blog indexes",
        ]
    }

    fn run(&self, input: &CheckInput, errors: &mut Vec<String>) {
        for page in &input.content.pages {
            let Some(locales) = page["locales"].as_object() else {
                continue;
            };

            for (locale, config) in locales {
                let output = output_path(locale, text(config, "slug"));
                check_publication(
                    input,
                    errors,
                    "page",
                    &format!("{}/{locale}", text(page, "id")),
                    text(config, "status") == "published",
                    &output,
                );
            }
        }

        for post in &input.content.posts {
            let Some(locales) = post["locales"].as_object() else {
                continue;
            };

            for (locale, config) in locales {
                let status = config
                    .get("status")
                    .and_then(Value::as_str)
                    .unwrap_or_else(|| text(post, "status"));
                let slug = config
                    .get("slug")
                    .and_then(Value::as_str)
                    .or_else(|| post.get("slug").and_then(Value::as_str))
                    .unwrap_or_else(|| text(post, "id"));

                check_publication(
                    input,
                    errors,
                    "blog post",
                    &format!("{}/{locale}", text(post, "id")),
                    status == "published",
                    &output_path(locale, slug),
                );
            }
        }
    }
}

fn output_path(locale: &str, slug: &str) -> String {
    if slug.is_empty() {
        format!("{locale}/index.html")
    } else {
        format!("{locale}/{slug}/index.html")
    }
}

fn check_publication(
    input: &CheckInput,
    errors: &mut Vec<String>,
    kind: &str,
    label: &str,
    published: bool,
    output: &str,
) {
    let exists = input.dist.has_file(output);

    if published && !exists {
        errors.push(format!(
            "Published {kind} is missing from dist: {label} -> dist/{output}"
        ));
    }

    if !published && exists {
        errors.push(format!(
            "Non-published {kind} exists in dist: {label} -> dist/{output}"
        ));
    }
}
