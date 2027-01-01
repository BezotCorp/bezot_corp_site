use serde_json::Value;

use crate::{
    rendered_route::RenderedRoute,
    site_context::{SiteContext, text},
    site_urls::normalize_route_path,
};

/// Apache rewrite rules: redirects, gone URLs, prerendered routes and a real 404.
pub(crate) struct RewriteRulesBuilder<'a> {
    context: &'a SiteContext<'a>,
}

impl<'a> RewriteRulesBuilder<'a> {
    pub(crate) fn new(context: &'a SiteContext<'a>) -> Self {
        Self { context }
    }

    pub(crate) fn build(&self, routes: &[RenderedRoute]) -> String {
        let mut lines: Vec<String> = [
            "RewriteEngine On",
            "",
            "# Existing files and directories",
            "RewriteCond %{REQUEST_FILENAME} -f [OR]",
            "RewriteCond %{REQUEST_FILENAME} -d",
            "RewriteRule ^ - [L]",
            "",
            "# Explicit redirects",
        ]
        .map(String::from)
        .to_vec();

        for redirect in self.context.redirects() {
            let from = text(redirect, "from");

            if from == "/" {
                continue;
            }

            let status = redirect
                .get("status")
                .and_then(Value::as_u64)
                .unwrap_or(301);
            lines.push(format!(
                "RewriteRule ^{}/?$ {} [R={status},L]",
                escape_rewrite_path(from),
                normalize_route_path(text(redirect, "to")),
            ));
        }

        lines.extend(["".to_string(), "# Gone URLs".to_string()]);

        for gone_path in self.context.gone_routes().iter().filter_map(Value::as_str) {
            lines.push(format!(
                "RewriteRule ^{}/?$ - [G,L]",
                escape_rewrite_path(gone_path)
            ));
        }

        lines.extend(["".to_string(), "# Known prerendered routes".to_string()]);

        for route in routes {
            let pattern = escape_rewrite_path(&route.path);

            if pattern.is_empty() {
                lines.push("RewriteRule ^$ /index.html [L]".to_string());
            } else {
                lines.push(format!(
                    "RewriteRule ^{pattern}/?$ /{pattern}/index.html [L]"
                ));
            }
        }

        lines.extend(
            [
                "",
                "# Real 404 for unknown URLs",
                "ErrorDocument 404 /404.html",
                "RewriteRule ^ - [R=404,L]",
                "",
            ]
            .map(String::from),
        );

        format!("{}\n", lines.join("\n"))
    }
}

fn escape_rewrite_path(route_path: &str) -> String {
    let normalized = normalize_route_path(route_path);
    let trimmed = normalized.trim_start_matches('/').trim_end_matches('/');
    let mut escaped = String::with_capacity(trimmed.len());

    for character in trimmed.chars() {
        if ".*+?^${}()|[]\\".contains(character) {
            escaped.push('\\');
        }
        escaped.push(character);
    }

    escaped
}
