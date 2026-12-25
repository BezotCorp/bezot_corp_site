use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub(crate) enum CardinalityRule {
    AtMostOne,
    Many,
}

impl CardinalityRule {
    pub(crate) fn allows(&self, count: usize) -> bool {
        match self {
            Self::AtMostOne => count <= 1,
            Self::Many => true,
        }
    }
}
