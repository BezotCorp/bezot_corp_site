use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct BlockComponent {
    pub module: String,
    pub export: String,
}
