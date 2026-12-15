use std::io;
use std::path::Path;

use serde_json::{Value, json};

use bezotcorp_site_common::invalid_data;
use bezotcorp_site_filesystem::{Directory, File, RelativePath};

use crate::collaborators::assignment::Assignment;
use crate::collaborators::tool_request::ToolRequest;
use crate::tools::combined_catalog;

const MAXIMUM_REQUESTS: usize = 256;

#[derive(Debug)]
pub(crate) struct ToolRequestStore {
    requests: Vec<ToolRequest>,
}

impl ToolRequestStore {
    pub(crate) fn load(directory: &Path) -> io::Result<Self> {
        let storage = Directory::open(directory)?;
        let path = RelativePath::new("tool-requests.json")?;

        let requests = if storage.entry_kind(&path)?.is_some() {
            let content = File::read(&storage, &path)?;
            serde_json::from_slice(&content).map_err(invalid_data)?
        } else {
            Vec::new()
        };

        Ok(Self { requests })
    }

    pub(crate) fn context(&self) -> Value {
        json!({
            "requests": self.requests,
        })
    }

    pub(crate) fn request(
        &mut self,
        directory: &Path,
        assignment: &Assignment,
        name: &str,
        reason: &str,
    ) -> io::Result<Value> {
        let name = name.trim();
        let reason = reason.trim();

        if name.is_empty() || name == "finish_session" {
            return Err(invalid_data("Invalid requested tool"));
        }

        if reason.is_empty() || reason.len() > 1024 {
            return Err(invalid_data("Invalid tool request reason"));
        }

        if assignment.tools().iter().any(|tool| tool == name) {
            return Ok(json!({
                "tool": name,
                "status": "already_granted",
            }));
        }

        let catalog = combined_catalog()?;
        let exists = catalog
            .as_array()
            .into_iter()
            .flatten()
            .any(|definition| definition["type"] == name);

        if !exists {
            return Err(io::Error::other(format!(
                "Unknown tool capability: {name}",
            )));
        }

        if let Some(request) = self.requests.iter().rev().find(|request| {
            request.name() == name && request.status() == "pending"
        }) {
            return Ok(json!({
                "tool": request.name(),
                "status": request.status(),
            }));
        }

        if self.requests.len() >= MAXIMUM_REQUESTS {
            return Err(io::Error::other(
                "Tool request storage limit reached",
            ));
        }

        self.requests.push(ToolRequest::new(name, reason));
        self.save(directory)?;

        Ok(json!({
            "tool": name,
            "status": "pending",
        }))
    }

    pub(crate) fn resolve(
        &mut self,
        directory: &Path,
        name: &str,
        status: &str,
    ) -> io::Result<()> {
        if !matches!(status, "granted" | "declined" | "revoked") {
            return Err(invalid_data("Invalid tool request status"));
        }

        if let Some(request) = self.requests.iter_mut().rev().find(|request| {
            request.name() == name && request.status() == "pending"
        }) {
            request.resolve(status);
        }

        self.save(directory)
    }

    fn save(&self, directory: &Path) -> io::Result<()> {
        let storage = Directory::open(directory)?;
        let path = RelativePath::new("tool-requests.json")?;
        let content = serde_json::to_vec_pretty(&self.requests)
            .map_err(invalid_data)?;

        File::replace(&storage, &path, &content)
            .map_err(io::Error::from)
    }
}
