use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub(crate) enum PlacementRule {
    PageStart,
    Anywhere,
}

impl PlacementRule {
    pub(crate) fn allows(&self, index: usize) -> bool {
        match self {
            Self::PageStart => index == 0,
            Self::Anywhere => true,
        }
    }
}
