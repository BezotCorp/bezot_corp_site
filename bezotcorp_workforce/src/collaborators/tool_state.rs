use std::{collections::BTreeSet, io, path::Path};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use bezotcorp_site_common::invalid_data;
use bezotcorp_site_filesystem::{Directory, File, RelativePath};

use crate::collaborators::{Assignment, ToolRequest};
use crate::invalid_input::invalid_input;
use crate::tools::{ToolCatalog, ToolRegistry};

const MAXIMUM_REQUESTS: usize = 256;

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ToolState {
    granted: Vec<String>,
    requests: Vec<ToolRequest>,
}

impl ToolState {
    pub(crate) fn initialize(
        directory: &Path,
        assignment: &Assignment,
        initial_permissions: &[String],
    ) -> io::Result<()> {
        let storage = Directory::open(directory)?;
        let path = RelativePath::new("tool-state.json")?;

        if storage.entry_kind(&path)?.is_some() {
            Self::load(directory, assignment)?;
            return Ok(());
        }

        let granted = if assignment.legacy_tools().is_empty() {
            initial_permissions.to_vec()
        } else {
            assignment.legacy_tools().to_vec()
        };

        let requests = Self::load_legacy_requests(directory)?;

        let state = Self { granted, requests };

        state.validate()?;
        state.save(directory)
    }

    pub(crate) fn load(directory: &Path, assignment: &Assignment) -> io::Result<Self> {
        let storage = Directory::open(directory)?;
        let path = RelativePath::new("tool-state.json")?;

        if storage.entry_kind(&path)?.is_some() {
            let content = File::read(&storage, &path)?;
            let state: Self = serde_json::from_slice(&content).map_err(invalid_data)?;

            state.validate()?;
            return Ok(state);
        }

        let state = Self {
            granted: assignment.legacy_tools().to_vec(),
            requests: Self::load_legacy_requests(directory)?,
        };

        state.validate()?;
        state.save(directory)?;

        Ok(state)
    }

    pub(crate) fn granted(&self) -> &[String] {
        &self.granted
    }

    pub(crate) fn context(&self) -> Value {
        json!({
            "requests": self.requests,
        })
    }

    pub(crate) fn request(
        &mut self,
        directory: &Path,
        name: &str,
        reason: &str,
    ) -> io::Result<Value> {
        let name = name.trim();
        let reason = reason.trim();

        Self::validate_tool_name(name)?;

        if reason.is_empty() || reason.len() > 1024 {
            return Err(invalid_data("Invalid tool request reason"));
        }

        if self.granted.iter().any(|tool| tool == name) {
            return Ok(json!({
                "tool": name,
                "status": "already_granted",
            }));
        }

        if let Some(request) = self
            .requests
            .iter()
            .rev()
            .find(|request| request.name() == name && request.status() == "pending")
        {
            return Ok(json!({
                "tool": request.name(),
                "status": request.status(),
            }));
        }

        if self.requests.len() >= MAXIMUM_REQUESTS {
            return Err(io::Error::other("Tool request storage limit reached"));
        }

        self.requests.push(ToolRequest::new(name, reason));

        self.save(directory)?;

        Ok(json!({
            "tool": name,
            "status": "pending",
        }))
    }

    pub(crate) fn grant(&mut self, directory: &Path, name: &str) -> io::Result<bool> {
        Self::validate_tool_name(name)?;

        let changed = !self.granted.iter().any(|tool| tool == name);

        if changed {
            self.granted.push(name.to_string());
        }

        self.resolve_request(name, "granted")?;
        self.validate()?;
        self.save(directory)?;

        Ok(changed)
    }

    pub(crate) fn revoke(&mut self, directory: &Path, name: &str) -> io::Result<bool> {
        Self::validate_tool_name(name)?;

        let previous = self.granted.len();
        self.granted.retain(|tool| tool != name);
        let changed = self.granted.len() != previous;

        self.resolve_request(name, "revoked")?;
        self.validate()?;
        self.save(directory)?;

        Ok(changed)
    }

    pub(crate) fn decline(&mut self, directory: &Path, name: &str) -> io::Result<()> {
        Self::validate_tool_name(name)?;

        self.resolve_request(name, "declined")?;
        self.validate()?;
        self.save(directory)
    }

    fn resolve_request(&mut self, name: &str, status: &str) -> io::Result<()> {
        if !matches!(status, "granted" | "declined" | "revoked") {
            return Err(invalid_data("Invalid tool request status"));
        }

        if let Some(request) = self
            .requests
            .iter_mut()
            .rev()
            .find(|request| request.name() == name && request.status() == "pending")
        {
            request.resolve(status);
        }

        Ok(())
    }

    fn validate(&self) -> io::Result<()> {
        if self
            .granted
            .iter()
            .any(|name| name.trim().is_empty() || name == "finish_session")
        {
            return Err(invalid_data("Invalid granted tool"));
        }

        let unique = self.granted.iter().collect::<BTreeSet<_>>();

        if unique.len() != self.granted.len() {
            return Err(invalid_data("Duplicate granted tool"));
        }

        ToolRegistry::new(ToolCatalog::combined().into_value(), &self.granted)?;

        if self.requests.len() > MAXIMUM_REQUESTS {
            return Err(invalid_data("Too many tool requests"));
        }

        Ok(())
    }

    fn validate_tool_name(name: &str) -> io::Result<()> {
        if name.is_empty() || name == "finish_session" {
            return Err(invalid_input("Invalid tool permission"));
        }

        ToolRegistry::new(ToolCatalog::combined().into_value(), &[name.to_string()])?;

        Ok(())
    }

    fn save(&self, directory: &Path) -> io::Result<()> {
        let storage = Directory::open(directory)?;
        let path = RelativePath::new("tool-state.json")?;

        let content = serde_json::to_vec_pretty(self).map_err(invalid_data)?;

        File::replace(&storage, &path, &content).map_err(io::Error::from)
    }

    fn load_legacy_requests(directory: &Path) -> io::Result<Vec<ToolRequest>> {
        let storage = Directory::open(directory)?;
        let path = RelativePath::new("tool-requests.json")?;

        if storage.entry_kind(&path)?.is_none() {
            return Ok(Vec::new());
        }

        let content = File::read(&storage, &path)?;

        serde_json::from_slice(&content).map_err(invalid_data)
    }
}
