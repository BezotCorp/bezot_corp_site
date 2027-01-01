use crate::{
    check_input::CheckInput,
    output_check::{OutputCheck, is_excluded},
};

pub(crate) struct HtmlStructureCheck;

impl OutputCheck for HtmlStructureCheck {
    fn name(&self) -> &'static str {
        "HTML structure"
    }

    fn guarantees(&self) -> &'static [&'static str] {
        &[
            "HTML outputs include required structural markers",
            "h1 structure is checked",
            "links include href attributes",
        ]
    }

    fn run(&self, input: &CheckInput, errors: &mut Vec<String>) {
        let rules = &input.invariants.html;

        for dist_page in &input.dist.html_pages {
            if is_excluded(&dist_page.relative_path, &rules.exclude_files) {
                continue;
            }

            let page = &dist_page.page;
            let path = format!("dist/{}", dist_page.relative_path);

            if rules.require_html_lang && page.lang.is_empty() {
                errors.push(format!("{path} must include html lang"));
            }

            if rules.require_single_h1 && page.h1_count() != 1 {
                errors.push(format!("{path} must include exactly one <h1>"));
            }

            for anchor in &page.anchors {
                if anchor.href.as_deref().is_none_or(str::is_empty) {
                    errors.push(format!(
                        "{path} link must include href: {}",
                        anchor.start_tag
                    ));
                }
            }
        }
    }
}
