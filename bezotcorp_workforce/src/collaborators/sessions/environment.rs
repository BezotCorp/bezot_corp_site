use std::{collections::BTreeSet, io};

use serde_json::Value;

use crate::collaborators::AccessSnapshot;

/// Where the actions of a session happen. Both methods receive what the
/// collaborator may do at that very moment.
pub(crate) trait Environment {
    fn context(&self, access: &AccessSnapshot, scope: &BTreeSet<String>) -> io::Result<Value>;
    fn execute(
        &mut self,
        action: Value,
        access: &AccessSnapshot,
        scope: &BTreeSet<String>,
        checkpoint: &dyn Fn() -> io::Result<()>,
    ) -> io::Result<Value>;
    fn observe(&mut self, _: &Value, _: &BTreeSet<String>) -> io::Result<()> {
        Ok(())
    }
    fn finish(
        &mut self,
        _: &str,
        _: &str,
        _: &BTreeSet<String>,
        _: &dyn Fn() -> io::Result<()>,
    ) -> io::Result<()> {
        Ok(())
    }
}
