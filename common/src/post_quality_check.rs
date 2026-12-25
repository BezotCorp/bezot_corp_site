use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct PostQualityCheck {
    label: &'static str,
    passed: bool,
}

impl PostQualityCheck {
    pub(crate) fn new(label: &'static str, passed: bool) -> Self {
        Self { label, passed }
    }

    pub fn label(&self) -> &'static str {
        self.label
    }

    pub fn passed(&self) -> bool {
        self.passed
    }
}
