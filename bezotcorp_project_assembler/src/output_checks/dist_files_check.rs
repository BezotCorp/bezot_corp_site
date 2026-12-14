use crate::{check_input::CheckInput, output_check::OutputCheck};

/// Required and forbidden files, and forbidden text in public files.
pub(crate) struct DistFilesCheck;

impl OutputCheck for DistFilesCheck {
    fn name(&self) -> &'static str {
        "Production files"
    }

    fn guarantees(&self) -> &'static [&'static str] {
        &[
            "required production files exist",
            "forbidden production paths are absent",
            "public text outputs do not contain forbidden text",
            "HTML outputs exist",
        ]
    }

    fn run(&self, input: &CheckInput, errors: &mut Vec<String>) {
        let dist = input.dist;
        let rules = &input.invariants.dist;

        if !dist.exists {
            errors.push("Missing production directory: dist".to_string());
            return;
        }

        for required in &rules.required_files {
            if !dist.has_file(required) {
                errors.push(format!("Missing required production file: dist/{required}"));
            }
        }

        for forbidden in &rules.forbidden_paths {
            if dist.has_path(forbidden) {
                errors.push(format!(
                    "Forbidden production path exists: dist/{forbidden}"
                ));
            }
        }

        for file in &dist.text_files {
            for forbidden in &rules.forbidden_public_text {
                if file.text.contains(forbidden.as_str()) {
                    errors.push(format!(
                        "dist/{} must not include: {forbidden}",
                        file.relative_path
                    ));
                }
            }
        }

        if dist.html_pages.is_empty() {
            errors.push("Production dist must contain HTML files".to_string());
        }
    }
}
