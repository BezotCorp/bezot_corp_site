use crate::{
    check_input::CheckInput,
    output_check::{OutputCheck, is_excluded},
};

/// Internal links must resolve to a file of the production output.
pub(crate) struct HtmlReferenceCheck;

impl OutputCheck for HtmlReferenceCheck {
    fn name(&self) -> &'static str {
        "HTML references"
    }

    fn guarantees(&self) -> &'static [&'static str] {
        &["internal links point to existing dist targets"]
    }

    fn run(&self, input: &CheckInput, errors: &mut Vec<String>) {
        let rules = &input.invariants.html;

        if !rules.require_internal_links_to_exist {
            return;
        }

        for dist_page in &input.dist.html_pages {
            if is_excluded(&dist_page.relative_path, &rules.exclude_files) {
                continue;
            }

            for anchor in &dist_page.page.anchors {
                let Some(href) = anchor.href.as_deref().filter(|href| is_internal(href)) else {
                    continue;
                };

                let target = target_of(href);

                if !input.dist.has_file(&target) {
                    errors.push(format!(
                        "dist/{} internal link points to missing dist target: {href} -> dist/{target}",
                        dist_page.relative_path
                    ));
                }
            }
        }
    }
}

fn is_internal(href: &str) -> bool {
    href.starts_with('/') && !href.starts_with("//")
}

/// The file a site-absolute link resolves to in the production output.
fn target_of(href: &str) -> String {
    let path = href.split('#').next().unwrap_or_default();
    let path = path.split('?').next().unwrap_or_default();
    let relative = path.trim_start_matches('/');

    if relative.is_empty() {
        "index.html".to_string()
    } else if is_asset(relative) {
        relative.to_string()
    } else {
        format!("{}/index.html", relative.trim_end_matches('/'))
    }
}

fn is_asset(path: &str) -> bool {
    path.rsplit_once('.').is_some_and(|(_, extension)| {
        !extension.is_empty() && extension.chars().all(|c| c.is_ascii_alphanumeric())
    })
}
