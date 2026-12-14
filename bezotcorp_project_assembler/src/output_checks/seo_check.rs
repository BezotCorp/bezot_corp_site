use crate::{
    check_input::CheckInput,
    output_check::{OutputCheck, is_excluded},
};

pub(crate) struct SeoCheck;

impl OutputCheck for SeoCheck {
    fn name(&self) -> &'static str {
        "SEO"
    }

    fn guarantees(&self) -> &'static [&'static str] {
        &[
            "HTML outputs respect configured SEO requirements",
            "title, meta description and canonical are checked",
            "canonical URLs match generated routes",
        ]
    }

    fn run(&self, input: &CheckInput, errors: &mut Vec<String>) {
        let rules = &input.invariants.seo;
        let host = input
            .invariants
            .sitemap
            .require_canonical_host
            .trim_end_matches('/');

        for dist_page in &input.dist.html_pages {
            if is_excluded(&dist_page.relative_path, &rules.exclude_files) {
                continue;
            }

            let page = &dist_page.page;
            let path = format!("dist/{}", dist_page.relative_path);
            let description = page.meta_content("description");

            if rules.require_title && page.title.is_empty() {
                errors.push(format!("{path} must include a non-empty <title>"));
            }

            if rules.require_meta_description && description.is_empty() {
                errors.push(format!("{path} must include a non-empty meta description"));
            }

            if rules.require_canonical && page.canonical.is_empty() {
                errors.push(format!("{path} must include a non-empty canonical link"));
            }

            if rules.require_canonical_matches_route
                && let Some(route) = &dist_page.route
            {
                let expected = format!("{host}{route}");

                if with_trailing_slash(&page.canonical) != with_trailing_slash(&expected) {
                    errors.push(format!(
                        "{path} canonical must match its route: {} !== {expected}",
                        page.canonical
                    ));
                }
            }

            if rules.require_html_lang && page.lang.is_empty() {
                errors.push(format!("{path} must include html lang"));
            }

            if rules.require_single_h1 && page.h1_count() != 1 {
                errors.push(format!("{path} must include exactly one <h1>"));
            }

            if rules.forbid_noindex_on_published_pages
                && page
                    .meta_content("robots")
                    .split(',')
                    .any(|directive| directive.trim().eq_ignore_ascii_case("noindex"))
            {
                errors.push(format!("{path} must not include noindex"));
            }
        }
    }
}

fn with_trailing_slash(url: &str) -> String {
    if url.ends_with('/') {
        url.to_string()
    } else {
        format!("{url}/")
    }
}
