use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub(crate) enum BlockSource {
    Content,
    Runtime,
}

impl BlockSource {
    pub(crate) fn is_content(&self) -> bool {
        matches!(self, Self::Content)
    }
}
