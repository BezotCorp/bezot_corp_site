use std::{collections::BTreeSet, io, path::Path};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use bezotcorp_site_common::invalid_data;
use bezotcorp_site_filesystem::{Directory, File, RelativePath};

use crate::collaborators::{RoleProfile, ToolRequest};
use crate::invalid_input::invalid_input;
use crate::tools::{ToolCatalog, ToolRegistry};

const MAXIMUM_REQUESTS: usize = 256;

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ToolState {
    individual_grants: Vec<String>,
    requests: Vec<ToolRequest>,
}

impl ToolState {
    pub(crate) fn initialize(directory: &Path) -> io::Result<()> {
        let storage = Directory::open(directory)?;
        let path = RelativePath::new("tool-state.json")?;

        if storage.entry_kind(&path)?.is_some() {
            return Ok(());
        }

        let state = Self {
            individual_grants: Vec::new(),
            requests: Vec::new(),
        };

        state.validate(RoleProfile::General)?;
        state.save(directory)
    }

    pub(crate) fn load(
        directory: &Path,
        profile: RoleProfile,
    ) -> io::Result<Self> {
        let storage = Directory::open(directory)?;
        let path = RelativePath::new("tool-state.json")?;

        let content = File::read(&storage, &path)?;

        let state: Self =
            serde_json::from_slice(&content).map_err(invalid_data)?;

        state.validate(profile)?;

        Ok(state)
    }

    pub(crate) fn effective_permissions(
        &self,
        profile: RoleProfile,
    ) -> io::Result<Vec<String>> {
        let mut permissions = profile.permissions()?;

        permissions.extend(self.individual_grants.iter().cloned());

        permissions.sort();
        permissions.dedup();

        ToolRegistry::new(
            ToolCatalog::combined().into_value(),
            &permissions,
        )?;

        Ok(permissions)
    }

    pub(crate) fn context(
        &self,
        profile: RoleProfile,
    ) -> io::Result<Value> {
        Ok(json!({
            "required_by_role": profile.permissions()?,
            "individual_grants": self.individual_grants,
            "effective": self.effective_permissions(profile)?,
            "requests": self.requests,
        }))
    }

    pub(crate) fn request(
        &mut self,
        directory: &Path,
        profile: RoleProfile,
        name: &str,
        reason: &str,
    ) -> io::Result<Value> {
        let name = name.trim();
        let reason = reason.trim();

        Self::validate_tool_name(name)?;

        if reason.is_empty() || reason.len() > 1024 {
            return Err(invalid_data(
                "Invalid tool request reason",
            ));
        }

        if self
            .effective_permissions(profile)?
            .iter()
            .any(|tool| tool == name)
        {
            return Ok(json!({
                "tool": name,
                "status": "already_granted",
            }));
        }

        if let Some(request) = self
            .requests
            .iter()
            .rev()
            .find(|request| {
                request.name() == name
                    && request.status() == "pending"
            })
        {
            return Ok(json!({
                "tool": request.name(),
                "status": request.status(),
            }));
        }

        if self.requests.len() >= MAXIMUM_REQUESTS {
            let oldest_resolved = self.requests.iter().position(|request| {
                request.status() != "pending"
            });

            match oldest_resolved {
                Some(index) => {
                    self.requests.remove(index);
                }
                None => {
                    return Err(io::Error::other(
                        "Pending tool request storage limit reached",
                    ));
                }
            }
        }

        self.requests.push(ToolRequest::new(name, reason));

        self.validate(profile)?;
        self.save(directory)?;

        Ok(json!({
            "tool": name,
            "status": "pending",
        }))
    }

    pub(crate) fn grant(
        &mut self,
        directory: &Path,
        profile: RoleProfile,
        name: &str,
    ) -> io::Result<bool> {
        Self::validate_tool_name(name)?;

        if profile
            .permissions()?
            .iter()
            .any(|tool| tool == name)
        {
            self.resolve_request(name, "granted")?;
            self.validate(profile)?;
            self.save(directory)?;

            return Ok(false);
        }

        let changed = !self
            .individual_grants
            .iter()
            .any(|tool| tool == name);

        if changed {
            self.individual_grants.push(name.to_string());
        }

        self.resolve_request(name, "granted")?;
        self.validate(profile)?;
        self.save(directory)?;

        Ok(changed)
    }

    pub(crate) fn revoke(
        &mut self,
        directory: &Path,
        profile: RoleProfile,
        name: &str,
    ) -> io::Result<bool> {
        Self::validate_tool_name(name)?;

        if profile
            .permissions()?
            .iter()
            .any(|tool| tool == name)
        {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Tool permission is required by the collaborator role",
            ));
        }

        let previous = self.individual_grants.len();

        self.individual_grants
            .retain(|tool| tool != name);

        let changed =
            self.individual_grants.len() != previous;

        self.resolve_request(name, "revoked")?;
        self.validate(profile)?;
        self.save(directory)?;

        Ok(changed)
    }

    pub(crate) fn decline(
        &mut self,
        directory: &Path,
        profile: RoleProfile,
        name: &str,
    ) -> io::Result<()> {
        Self::validate_tool_name(name)?;

        self.resolve_request(name, "declined")?;
        self.validate(profile)?;
        self.save(directory)
    }

    pub(in crate::collaborators) fn reconcile_assignment(
        &mut self,
        directory: &Path,
        previous: RoleProfile,
        next: RoleProfile,
    ) -> io::Result<()> {
        self.validate(previous)?;
        let required = next.permissions()?;
        for request in &mut self.requests {
            if request.status() == "pending"
                && required.iter().any(|name| name == request.name())
            {
                request.resolve("granted");
            }
        }
        self.validate(next)?;
        self.save(directory)
    }

    fn resolve_request(
        &mut self,
        name: &str,
        status: &str,
    ) -> io::Result<()> {
        if !matches!(
            status,
            "granted" | "declined" | "revoked"
        ) {
            return Err(invalid_data(
                "Invalid tool request status",
            ));
        }

        if let Some(request) = self
            .requests
            .iter_mut()
            .rev()
            .find(|request| {
                request.name() == name
                    && request.status() == "pending"
            })
        {
            request.resolve(status);
        }

        Ok(())
    }

    fn validate(&self, profile: RoleProfile) -> io::Result<()> {
        if self.individual_grants.iter().any(|name| {
            name.trim().is_empty()
                || name == "finish_session"
        }) {
            return Err(invalid_data(
                "Invalid individual tool grant",
            ));
        }

        let unique =
            self.individual_grants.iter().collect::<BTreeSet<_>>();

        if unique.len() != self.individual_grants.len() {
            return Err(invalid_data(
                "Duplicate individual tool grant",
            ));
        }

        ToolRegistry::new(
            ToolCatalog::combined().into_value(),
            &self.individual_grants,
        )?;

        if self.requests.len() > MAXIMUM_REQUESTS {
            return Err(invalid_data("Too many tool requests"));
        }

        let effective = self.effective_permissions(profile)?;
        let mut pending = BTreeSet::new();

        for request in &self.requests {
            request.validate()?;
            Self::validate_tool_name(request.name())?;

            if request.status() == "pending" {
                if effective
                    .iter()
                    .any(|tool| tool == request.name())
                {
                    return Err(invalid_data(
                        "Granted tool cannot have a pending request",
                    ));
                }

                if !pending.insert(request.name()) {
                    return Err(invalid_data(
                        "Duplicate pending tool request",
                    ));
                }
            }
        }

        Ok(())
    }

    fn validate_tool_name(name: &str) -> io::Result<()> {
        if name.is_empty() || name == "finish_session" {
            return Err(invalid_input(
                "Invalid tool permission",
            ));
        }

        ToolRegistry::new(
            ToolCatalog::combined().into_value(),
            &[name.to_string()],
        )?;

        Ok(())
    }

    fn save(&self, directory: &Path) -> io::Result<()> {
        let storage = Directory::open(directory)?;
        let path = RelativePath::new("tool-state.json")?;

        let content =
            serde_json::to_vec_pretty(self).map_err(invalid_data)?;

        File::replace(&storage, &path, &content)
            .map_err(io::Error::from)
    }
}
