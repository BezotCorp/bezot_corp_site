use std::io;

use serde_json::Value;

pub(crate) trait Environment {
    fn context(&self) -> io::Result<Value>;

    fn execute(&mut self, action: Value) -> io::Result<Value>;

    fn observe(&mut self, _: &Value) -> io::Result<()> {
        Ok(())
    }

    fn finish(
        &mut self,
        _: &str,
        _: &str,
    ) -> io::Result<()> {
        Ok(())
    }
}
