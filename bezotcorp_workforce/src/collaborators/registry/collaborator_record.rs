use serde::{Deserialize, Serialize};

use bezotcorp_site_common::{
    new_uuid, today_yyyy_mm_dd,
};

#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct CollaboratorRecord {
    id: String,
    created_at: String,
}

impl CollaboratorRecord {
    pub(crate) fn new() -> Self {
        Self {
            id: new_uuid(),
            created_at: today_yyyy_mm_dd(),
        }
    }

    pub(crate) fn id(&self) -> &str {
        &self.id
    }

    pub(crate) fn created_at(&self) -> &str {
        &self.created_at
    }
}
