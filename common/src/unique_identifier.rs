use uuid::Uuid;

pub fn new_uuid() -> String {
    Uuid::now_v7().to_string()
}
