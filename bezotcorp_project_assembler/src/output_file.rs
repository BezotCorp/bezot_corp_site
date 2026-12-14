use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct OutputFile {
    pub(crate) path: String,
    pub(crate) source_path: String,
    pub(crate) source_hash: String,
}

impl OutputFile {
    pub(crate) fn outputs_by_path(outputs: &[OutputFile]) -> BTreeMap<String, &Self> {
        outputs
            .iter()
            .map(|output| (output.path.clone(), output))
            .collect()
    }
}
