use crate::{
    check_input::CheckInput,
    output_check::{OutputCheck, is_excluded},
};

pub(crate) struct HtmlAccessibilityCheck;

impl OutputCheck for HtmlAccessibilityCheck {
    fn name(&self) -> &'static str {
        "HTML accessibility"
    }

    fn guarantees(&self) -> &'static [&'static str] {
        &[
            "image alt attributes are checked",
            "aria-label and aria-hidden misuse are checked",
            "links and buttons expose accessible text",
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

            if rules.require_image_alt {
                for image in &page.images_without_alt {
                    errors.push(format!("{path} image must include alt: {image}"));
                }
            }

            if rules.forbid_empty_aria_label {
                for element in &page.empty_aria_labels {
                    errors.push(format!(
                        "{path} must not include empty aria-label: {element}"
                    ));
                }
            }

            if rules.forbid_focusable_aria_hidden {
                for element in &page.focusable_hidden_elements {
                    errors.push(format!(
                        "{path} must not hide focusable element with aria-hidden=true: {element}"
                    ));
                }
            }

            for link in page.anchors.iter().filter(|link| !link.has_accessible_text) {
                errors.push(format!(
                    "{path} link must include accessible text: {}",
                    link.start_tag
                ));
            }

            for button in page
                .buttons
                .iter()
                .filter(|button| !button.has_accessible_text)
            {
                errors.push(format!(
                    "{path} button must include accessible text: {}",
                    button.start_tag
                ));
            }
        }
    }
}
