use crate::check_input::CheckInput;

/// A rule applied to the production output. A check records every violation
/// it finds instead of stopping at the first one.
pub(crate) trait OutputCheck {
    fn name(&self) -> &'static str;

    /// What a successful run guarantees, printed when the check passes.
    fn guarantees(&self) -> &'static [&'static str];

    fn run(&self, input: &CheckInput, errors: &mut Vec<String>);
}

pub(crate) fn is_excluded(relative_path: &str, excluded_files: &[String]) -> bool {
    excluded_files
        .iter()
        .any(|excluded| excluded == relative_path)
}
