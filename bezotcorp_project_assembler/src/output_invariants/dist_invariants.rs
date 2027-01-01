use serde::Deserialize;

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct DistInvariants {
    pub(crate) required_files: Vec<String>,
    pub(crate) forbidden_paths: Vec<String>,
    pub(crate) forbidden_public_text: Vec<String>,
}
