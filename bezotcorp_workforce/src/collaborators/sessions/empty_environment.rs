use std::{collections::BTreeSet, io};

use serde_json::{Value, json};

use crate::collaborators::{AccessSnapshot, Environment};

pub(crate) struct EmptyEnvironment;

impl Environment for EmptyEnvironment {
    fn context(&self, _: &AccessSnapshot, _: &BTreeSet<String>) -> io::Result<Value> {
        Ok(json!({}))
    }

    fn execute(
        &mut self,
        _: Value,
        _: &AccessSnapshot,
        _: &BTreeSet<String>,
        _: &dyn Fn() -> io::Result<()>,
    ) -> io::Result<Value> {
        Err(io::Error::other("Unavailable tool"))
    }
}
