use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::input_role::InputRole;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct InputFile {
    pub(crate) path: String,
    pub(crate) size: u64,
    pub(crate) hash: String,
    pub(crate) role: InputRole,
}

impl InputFile {
    pub(crate) fn inputs_by_path(inputs: &[InputFile]) -> BTreeMap<String, &Self> {
        inputs
            .iter()
            .map(|input| (input.path.clone(), input))
            .collect()
    }
}
