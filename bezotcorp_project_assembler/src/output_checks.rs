mod dist_files_check;
mod html_accessibility_check;
mod html_reference_check;
mod html_structure_check;
mod publication_check;
mod seo_check;
mod sitemap_check;

use std::io;

use bezotcorp_site_common::invalid_data;

use crate::{check_input::CheckInput, output_check::OutputCheck};

/// Runs every output check against one snapshot of the production output.
pub(crate) struct OutputChecks;

impl OutputChecks {
    pub(crate) fn run(input: &CheckInput) -> io::Result<()> {
        let checks: [&dyn OutputCheck; 7] = [
            &dist_files_check::DistFilesCheck,
            &sitemap_check::SitemapCheck,
            &publication_check::PublicationCheck,
            &seo_check::SeoCheck,
            &html_structure_check::HtmlStructureCheck,
            &html_accessibility_check::HtmlAccessibilityCheck,
            &html_reference_check::HtmlReferenceCheck,
        ];
        let mut failures = Vec::new();

        for check in checks {
            let mut errors = Vec::new();
            check.run(input, &mut errors);

            if errors.is_empty() {
                println!("{} checks passed:", check.name());
                for guarantee in check.guarantees() {
                    println!("- {guarantee}");
                }
            } else {
                failures.push(format!(
                    "{} checks failed with {} error(s):\n- {}",
                    check.name(),
                    errors.len(),
                    errors.join("\n- ")
                ));
            }
        }

        if failures.is_empty() {
            Ok(())
        } else {
            Err(invalid_data(failures.join("\n\n")))
        }
    }
}
