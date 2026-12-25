use std::io;

use serde_json::Value;

use crate::collaborators::AccessSnapshot;

/// Where the actions of a session happen. Both methods receive what the
/// collaborator may do at that very moment.
pub(crate) trait Environment {
    fn context(&self, access: &AccessSnapshot) -> io::Result<Value>;
    fn execute(&mut self, action: Value, access: &AccessSnapshot) -> io::Result<Value>;
    fn observe(&mut self, _: &Value) -> io::Result<()> {
        Ok(())
    }
    fn finish(&mut self, _: &str, _: &str) -> io::Result<()> {
        Ok(())
    }
}
