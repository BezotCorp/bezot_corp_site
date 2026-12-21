use serde::{Deserialize, Serialize};

use crate::collaborators::CollaboratorKind;

use bezotcorp_site_common::{new_uuid, today_yyyy_mm_dd};

#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct CollaboratorRecord {
    id: String,
    created_at: String,
    #[serde(default)]
    kind: CollaboratorKind,
}

impl CollaboratorRecord {
    pub(crate) fn new(kind: CollaboratorKind) -> Self {
        Self {
            id: new_uuid(),
            created_at: today_yyyy_mm_dd(),
            kind,
        }
    }

    pub(crate) fn kind(&self) -> CollaboratorKind {
        self.kind
    }

    pub(crate) fn id(&self) -> &str {
        &self.id
    }

    pub(crate) fn created_at(&self) -> &str {
        &self.created_at
    }
}
