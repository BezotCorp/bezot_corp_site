use std::{io, path::Path};

use bezotcorp_common_graph::NodeId;
use serde::{Deserialize, Serialize};

use bezotcorp_site_common::invalid_data;
use bezotcorp_site_filesystem::{Directory, File, RelativePath};

const FILE: &str = "bezotcorp-organization.json";

/// Organization a collaborator clone works for. Branches, commits and
/// unfinished contributions stay in a clone: it never serves two
/// organizations or collaborators.
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RepositoryOwnership {
    organization_id: NodeId,
    collaborator_id: NodeId,
}

impl RepositoryOwnership {
    /// Reserves a clone for the first organization using it. The caller
    /// holds the lock of its Git directory.
    pub(crate) fn claim(
        git_directory: &Path,
        organization_id: NodeId,
        collaborator_id: NodeId,
    ) -> io::Result<()> {
        let storage = Directory::open(git_directory)?;
        let path = RelativePath::new(FILE)?;

        if storage.entry_kind(&path)?.is_none() {
            let content = serde_json::to_vec_pretty(&Self {
                organization_id,
                collaborator_id,
            })
            .map_err(invalid_data)?;

            return File::replace(&storage, &path, &content).map_err(io::Error::from);
        }

        let owner: Self =
            serde_json::from_slice(&File::read(&storage, &path)?).map_err(invalid_data)?;

        if owner.organization_id == organization_id && owner.collaborator_id == collaborator_id {
            return Ok(());
        }

        Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "This repository clone belongs to another collaborator or organization",
        ))
    }
}
