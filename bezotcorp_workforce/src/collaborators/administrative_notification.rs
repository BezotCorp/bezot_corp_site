use std::{fs, io, path::Path};

use bezotcorp_common_graph::{EdgeId, NodeId};
use serde::{Deserialize, Serialize};

use bezotcorp_site_common::invalid_data;
use bezotcorp_site_filesystem::{Directory, File, RelativePath};

use crate::collaborators::{AccessSnapshot, Attention, Registry, ToolRequests};

const DIRECTORY: &str = "notifications";

/// Announcement of an administrative decision to the collaborator it
/// concerns.
///
/// It is written before the decision and removed once delivered. After an
/// interruption it is therefore delivered late, or for a decision that was
/// not taken, but never lost: it only invites the collaborator to look at
/// their situation, which is always read from the graph.
///
/// The caller holds the administration lock of the registry.
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AdministrativeNotification {
    id: EdgeId,
    organization_id: NodeId,
    collaborator_id: NodeId,
    kind: String,
    event: String,
}

impl AdministrativeNotification {
    pub(crate) fn new(
        organization_id: NodeId,
        collaborator_id: NodeId,
        kind: &str,
        event: &str,
    ) -> Self {
        Self {
            id: EdgeId::new(),
            organization_id,
            collaborator_id,
            kind: kind.to_string(),
            event: event.to_string(),
        }
    }

    pub(crate) fn save(&self, root: &Path) -> io::Result<()> {
        let directory = root.join(DIRECTORY);

        fs::create_dir_all(&directory)?;

        let storage = Directory::open(&directory)?;
        let path = RelativePath::new(&self.file_name())?;
        let content = serde_json::to_vec_pretty(self).map_err(invalid_data)?;

        File::replace(&storage, &path, &content).map_err(io::Error::from)
    }

    /// Reconciles current rights before acknowledging the pending notification.
    pub(crate) fn deliver(&self, registry: &Registry) -> io::Result<()> {
        let directory = registry.personal_directory(self.collaborator_id)?;

        // Nobody watches a collaborator without a personal environment.
        if directory.is_dir() {
            let access = AccessSnapshot::load(
                registry.graph()?,
                self.organization_id,
                self.collaborator_id,
            )?;
            ToolRequests::reconcile(&directory, self.organization_id, &access.effective())?;

            Attention::notify(
                &Registry::partition(&directory, self.organization_id)?,
                &self.kind,
                &format!("{}:{}", self.event, self.id),
            )?;
        }

        self.discard(registry.root())
    }

    /// Delivers what an interruption left, whichever process wrote it. One
    /// failure does not hold back the others.
    pub(crate) fn deliver_pending(registry: &Registry) -> io::Result<()> {
        let directory = registry.root().join(DIRECTORY);

        if !directory.is_dir() {
            return Ok(());
        }

        let mut names = Vec::new();

        for entry in fs::read_dir(&directory)? {
            if let Ok(name) = entry?.file_name().into_string()
                && name.ends_with(".json")
            {
                names.push(name);
            }
        }

        names.sort();

        let storage = Directory::open(&directory)?;
        let mut outcome = Ok(());

        for name in names {
            let delivered = Self::load(&storage, &name)
                .and_then(|notification| notification.deliver(registry));

            if let Err(error) = delivered {
                outcome = Err(io::Error::new(error.kind(), format!("{name}: {error}")));
            }
        }

        outcome
    }

    pub(crate) fn discard(&self, root: &Path) -> io::Result<()> {
        match fs::remove_file(root.join(DIRECTORY).join(self.file_name())) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }

    fn load(storage: &Directory, name: &str) -> io::Result<Self> {
        let content = File::read(storage, &RelativePath::new(name)?)?;

        serde_json::from_slice(&content).map_err(invalid_data)
    }

    fn file_name(&self) -> String {
        format!("{}.json", self.id)
    }
}
