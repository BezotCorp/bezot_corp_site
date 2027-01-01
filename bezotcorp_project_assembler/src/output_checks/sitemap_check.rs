use std::collections::BTreeSet;

use crate::{
    check_input::CheckInput,
    output_check::{OutputCheck, is_excluded},
};

pub(crate) struct SitemapCheck;

impl OutputCheck for SitemapCheck {
    fn name(&self) -> &'static str {
        "Sitemap"
    }

    fn guarantees(&self) -> &'static [&'static str] {
        &[
            "sitemap locations target existing dist HTML files",
            "public HTML files are listed in sitemap",
        ]
    }

    fn run(&self, input: &CheckInput, errors: &mut Vec<String>) {
        let rules = &input.invariants.sitemap;
        let host = rules.require_canonical_host.as_str();
        let locations: BTreeSet<&str> = input
            .dist
            .sitemap_locations
            .iter()
            .map(String::as_str)
            .collect();

        if rules.require_loc_targets_to_exist_in_dist {
            for location in &locations {
                let Some(route) = location.strip_prefix(host) else {
                    errors.push(format!(
                        "sitemap.xml location must start with {host}: {location}"
                    ));
                    continue;
                };

                let route = route.trim_end_matches('/').trim_start_matches('/');
                let target = if route.is_empty() {
                    "index.html".to_string()
                } else {
                    format!("{route}/index.html")
                };

                if !input.dist.has_file(&target) {
                    errors.push(format!(
                        "sitemap.xml points to a missing HTML file: {location} -> dist/{target}"
                    ));
                }
            }
        }

        if rules.require_html_files_to_be_listed {
            for page in &input.dist.html_pages {
                if is_excluded(&page.relative_path, &rules.exclude_files) {
                    continue;
                }

                if let Some(route) = &page.route {
                    let location = format!("{}{route}", host.trim_end_matches('/'));

                    if !locations.contains(location.as_str()) {
                        errors.push(format!(
                            "HTML file is missing from sitemap.xml: dist/{} -> {location}",
                            page.relative_path
                        ));
                    }
                }
            }
        }
    }
}
