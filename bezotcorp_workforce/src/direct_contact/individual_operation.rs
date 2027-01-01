use std::io;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::collaborators::{DirectoryLock, EmploymentState, Registry, WorkingMemory};
use bezotcorp_common_graph::NodeId;

/// Voluntary personal operations for the authenticated identity alone.
/// Organizational permissions cannot grant a right to someone else's notes.
#[derive(Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum IndividualOperation {
    ListNotes {
        offset: usize,
    },
    ReadNote {
        id: String,
    },
    CreateNote {
        title: String,
        content: String,
    },
    UpdateNote {
        id: String,
        title: String,
        content: String,
    },
    DeleteNote {
        id: String,
    },
    WorkStatus,
    SetWorkStatus {
        status: String,
        reason: String,
    },
}

impl IndividualOperation {
    pub(crate) fn execute(self, registry: &Registry, actor: NodeId) -> io::Result<Value> {
        let directory = registry.individual_directory(actor)?;
        let lock = DirectoryLock::session(&directory)?;
        let result = match self {
            Self::WorkStatus => Ok(EmploymentState::load(&directory)?.context()),
            Self::SetWorkStatus { status, reason } => {
                EmploymentState::change(&directory, &status, &reason)
            }
            action => {
                let action = serde_json::to_value(action).map_err(io::Error::other)?;
                WorkingMemory::load(&directory)?.execute(&directory, &action)
            }
        };

        drop(lock);
        result
    }
}
