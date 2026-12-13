use serde::Deserialize;

#[derive(Debug, Deserialize, PartialEq, Eq)]
pub(crate) enum PlacementRule {
    PageStart,
    Anywhere,
}
