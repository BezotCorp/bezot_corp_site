use std::io;

use serde_json::{json, Value};

use crate::collaborators::Environment;

pub(crate) struct EmptyEnvironment;

impl Environment for EmptyEnvironment {
    fn context(&self) -> io::Result<Value> {
        Ok(json!({}))
    }

    fn execute(&mut self, _: Value) -> io::Result<Value> {
        Err(io::Error::other("Unavailable tool"))
    }
}
