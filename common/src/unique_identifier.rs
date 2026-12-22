use crate::UuidV7;

pub fn new_uuid() -> String {
    UuidV7::new().to_string()
}
