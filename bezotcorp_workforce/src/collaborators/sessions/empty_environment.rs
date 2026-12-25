use std::io;

use serde_json::{Value, json};

use crate::collaborators::{AccessSnapshot, Environment};

pub(crate) struct EmptyEnvironment;

impl Environment for EmptyEnvironment {
    fn context(&self, _: &AccessSnapshot) -> io::Result<Value> {
        Ok(json!({}))
    }

    fn execute(&mut self, _: Value, _: &AccessSnapshot) -> io::Result<Value> {
        Err(io::Error::other("Unavailable tool"))
    }
}
