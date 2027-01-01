use std::{collections::BTreeSet, io, path::Path};

use bezotcorp_common_graph::NodeId;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use bezotcorp_site_common::invalid_data;
use bezotcorp_site_filesystem::{Directory, File, RelativePath};

use crate::collaborators::{DirectoryLock, RecordArchive, Registry, ToolRequest};
use crate::tools::ToolCatalog;

const STORAGE_FILE: &str = "tool-requests.json";
const MAXIMUM_REQUESTS: usize = 256;
const MAXIMUM_STORAGE_BYTES: usize = 2 * 1024 * 1024;
const PAGE_SIZE: usize = 10;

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

        let content = File::read_bounded(&storage, &path, MAXIMUM_STORAGE_BYTES)?;
        let state: Self = serde_json::from_slice(&content).map_err(invalid_data)?;

        state.validate()?;

        Ok(state)
    }

    pub(crate) fn page(
        &self,
        directory: &Path,
        organization: NodeId,
        offset: usize,
    ) -> io::Result<Value> {
        let archive = Self::archive(directory, organization)?;
        let matching = self
            .requests
            .iter()
            .rev()
            .filter(|request| request.organization_id() == organization)
            .collect::<Vec<_>>();
        let active_ids = matching
            .iter()
            .map(|request| request.id())
            .collect::<BTreeSet<_>>();
        let mut ids = archive.ids()?;
        ids.retain(|id| !active_ids.contains(id.as_str()));
        let count = matching.len() + ids.len();

        let mut entries = matching
            .iter()
            .skip(offset)
            .take(PAGE_SIZE)
            .map(|request| serde_json::to_value(request).map_err(invalid_data))
            .collect::<io::Result<Vec<_>>>()?;
        if entries.len() < PAGE_SIZE {
            for id in ids
                .iter()
                .rev()
                .skip(offset.saturating_sub(matching.len()))
                .take(PAGE_SIZE - entries.len())
            {
                let request = Self::archived(&archive, organization, id)?
                    .ok_or_else(|| invalid_data("Missing archived tool request"))?;
                entries.push(serde_json::to_value(&request).map_err(invalid_data)?);
            }
        }
        let next_offset = offset.saturating_add(entries.len());
        Ok(json!({
            "count": count,
            "offset": offset,
            "next_offset": (next_offset < count).then_some(next_offset),
            "entries": entries,
        }))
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

        let lock = DirectoryLock::tool_administration(directory)?;
        let mut state = Self::load(directory)?;

        state.archive_completed(directory)?;
        if let Some(request) = state.pending(organization, name) {
            return Ok(json!({ "tool": name, "status": "pending", "request_id": request.id() }));
        }
        if state.requests.len() >= MAXIMUM_REQUESTS {
            return Err(io::Error::other(
                "Pending tool request storage limit reached",
            ));
        }

        let request = ToolRequest::new(organization, name, reason);
        request.validate()?;
        if state
            .requests
            .iter()
            .any(|previous| previous.id() == request.id())
            || Self::archived(
                &Self::archive(directory, organization)?,
                organization,
                request.id(),
            )?
            .is_some()
        {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "Tool request identifier already exists",
            ));
        }
        let result = json!({ "tool": name, "status": "pending", "request_id": request.id() });
        state.requests.push(request);
        state.save(directory)?;
        drop(lock);
        Ok(result)
    }

    pub(crate) fn decline(directory: &Path, organization: NodeId, name: &str) -> io::Result<()> {
        let lock = DirectoryLock::tool_administration(directory)?;
        let mut state = Self::load(directory)?;

        state
            .pending(organization, name)
            .ok_or_else(|| {
                io::Error::new(io::ErrorKind::NotFound, "No pending request for this tool")
            })?
            .resolve("declined");

        state.save(directory)?;
        if let Err(error) = state.archive_completed(directory) {
            eprintln!("Tool request archival postponed: {error}");
        }
        drop(lock);
        Ok(())
    }

    /// Closes the requests that a decision satisfied, whatever its form:
    /// individual grant, responsibility or position.
    pub(crate) fn reconcile(
        directory: &Path,
        organization: NodeId,
        effective: &[String],
    ) -> io::Result<()> {
        let lock = DirectoryLock::tool_administration(directory)?;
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

        let result = state.archive_completed(directory);
        drop(lock);
        result
    }

    fn archive(directory: &Path, organization: NodeId) -> io::Result<RecordArchive> {
        let professional = Registry::partition(directory, organization)?;
        RecordArchive::open_named(&professional, "tool-request-archive")
    }

    fn archived(
        archive: &RecordArchive,
        organization: NodeId,
        id: &str,
    ) -> io::Result<Option<ToolRequest>> {
        let request = archive.read::<ToolRequest>(id)?;
        if let Some(request) = &request {
            request.validate()?;
            if request.id() != id
                || request.organization_id() != organization
                || request.is_pending()
            {
                return Err(invalid_data("Invalid archived tool request"));
            }
        }
        Ok(request)
    }

    fn archive_completed(&mut self, directory: &Path) -> io::Result<()> {
        if self.requests.iter().all(ToolRequest::is_pending) {
            return Ok(());
        }
        let mut archived = BTreeSet::new();
        for request in self.requests.iter().filter(|request| !request.is_pending()) {
            let archive = Self::archive(directory, request.organization_id())?;
            archive.write(request.id(), request)?;
            archived.insert(request.id().to_string());
        }
        #[cfg(unix)]
        {
            bezotcorp_site_filesystem::Directory::sync(directory.join("organizations"))?;
            bezotcorp_site_filesystem::Directory::sync(directory)?;
        }
        self.requests
            .retain(|request| !archived.contains(request.id()));
        self.save(directory)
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
        let mut ids = BTreeSet::new();

        for request in &self.requests {
            request.validate()?;
            if !ids.insert(request.id()) {
                return Err(invalid_data("Duplicate tool request identifier"));
            }

            if request.is_pending() && !pending.insert((request.organization_id(), request.name()))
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

        if content.len() > MAXIMUM_STORAGE_BYTES {
            return Err(invalid_data("Tool request storage limit exceeded"));
        }
        File::replace(&storage, &path, &content)?;
        #[cfg(unix)]
        bezotcorp_site_filesystem::Directory::sync(directory)?;
        Ok(())
    }
}
