use serde::Deserialize;

#[derive(Debug, Deserialize, PartialEq, Eq)]
pub(crate) enum BlockSource {
    Content,
    Runtime,
}
