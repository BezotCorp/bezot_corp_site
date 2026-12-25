use std::{collections::BTreeSet, io, path::Path};

use bezotcorp_common_graph::NodeId;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use bezotcorp_site_common::invalid_data;
use bezotcorp_site_filesystem::{Directory, File, RelativePath};

use crate::collaborators::{DirectoryLock, ToolRequest};
use crate::tools::ToolCatalog;

const STORAGE_FILE: &str = "tool-requests.json";
const MAXIMUM_REQUESTS: usize = 256;

/// Requests a collaborator makes to obtain tools. They grant nothing: only
/// the graph does, once an administrator decides.
#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(transparent)]
pub(crate) struct ToolRequests {
    requests: Vec<ToolRequest>,
}

impl ToolRequests {
    pub(crate) fn load(directory: &Path) -> io::Result<Self> {
        let storage = Directory::open(directory)?;
        let path = RelativePath::new(STORAGE_FILE)?;

        if storage.entry_kind(&path)?.is_none() {
            return Ok(Self::default());
        }

        let content = File::read(&storage, &path)?;
        let state: Self = serde_json::from_slice(&content).map_err(invalid_data)?;

        state.validate()?;

        Ok(state)
    }

    pub(crate) fn context(&self, organization: NodeId) -> Value {
        json!(
            self.requests
                .iter()
                .filter(|request| request.organization_id() == organization)
                .collect::<Vec<_>>()
        )
    }

    pub(crate) fn submit(
        directory: &Path,
        organization: NodeId,
        effective: &[String],
        name: &str,
        reason: &str,
    ) -> io::Result<Value> {
        let name = name.trim();
        let reason = reason.trim();

        ToolCatalog::combined().require_permission(name)?;

        if effective.iter().any(|tool| tool == name) {
            return Ok(json!({
                "tool": name,
                "status": "already_granted",
                "note": "It is offered in the sessions that provide its workspace",
            }));
        }

        let _lock = DirectoryLock::tool_administration(directory)?;
        let mut state = Self::load(directory)?;

        if state.pending(organization, name).is_none() {
            if state.requests.len() >= MAXIMUM_REQUESTS {
                let resolved = state
                    .requests
                    .iter()
                    .position(|request| !request.is_pending())
                    .ok_or_else(|| {
                        io::Error::other("Pending tool request storage limit reached")
                    })?;

                state.requests.remove(resolved);
            }

            state
                .requests
                .push(ToolRequest::new(organization, name, reason));
            state.save(directory)?;
        }

        Ok(json!({ "tool": name, "status": "pending" }))
    }

    pub(crate) fn decline(
        directory: &Path,
        organization: NodeId,
        name: &str,
    ) -> io::Result<()> {
        let _lock = DirectoryLock::tool_administration(directory)?;
        let mut state = Self::load(directory)?;

        state
            .pending(organization, name)
            .ok_or_else(|| {
                io::Error::new(io::ErrorKind::NotFound, "No pending request for this tool")
            })?
            .resolve("declined");

        state.save(directory)
    }

    /// Closes the requests that a decision satisfied, whatever its form:
    /// individual grant, responsibility or position.
    pub(crate) fn reconcile(
        directory: &Path,
        organization: NodeId,
        effective: &[String],
    ) -> io::Result<()> {
        let _lock = DirectoryLock::tool_administration(directory)?;
        let mut state = Self::load(directory)?;
        let mut changed = false;

        for name in effective {
            if let Some(request) = state.pending(organization, name) {
                request.resolve("granted");
                changed = true;
            }
        }

        if changed {
            state.save(directory)?;
        }

        Ok(())
    }

    fn pending(&mut self, organization: NodeId, name: &str) -> Option<&mut ToolRequest> {
        self.requests.iter_mut().find(|request| {
            request.is_pending()
                && request.organization_id() == organization
                && request.name() == name
        })
    }

    fn validate(&self) -> io::Result<()> {
        if self.requests.len() > MAXIMUM_REQUESTS {
            return Err(invalid_data("Too many tool requests"));
        }

        let mut pending = BTreeSet::new();

        for request in &self.requests {
            request.validate()?;

            if request.is_pending()
                && !pending.insert((request.organization_id(), request.name()))
            {
                return Err(invalid_data("Duplicate pending tool request"));
            }
        }

        Ok(())
    }

    fn save(&self, directory: &Path) -> io::Result<()> {
        self.validate()?;

        let storage = Directory::open(directory)?;
        let path = RelativePath::new(STORAGE_FILE)?;
        let content = serde_json::to_vec_pretty(self).map_err(invalid_data)?;

        File::replace(&storage, &path, &content).map_err(io::Error::from)
    }
}
