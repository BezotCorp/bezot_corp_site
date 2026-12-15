use std::{
    io,
    path::{Path, PathBuf},
};

use serde_json::{json, Value};

use crate::collaborators::{Assignment, Attention, DirectoryLock, Registry, ToolState};

pub(crate) struct ToolAdministration<'a> {
    team: &'a Registry,
}

impl<'a> ToolAdministration<'a> {
    pub(crate) fn new(team: &'a Registry) -> Self {
        Self { team }
    }

    pub(crate) fn describe(&self, key: &str) -> io::Result<Value> {
        let directory = self.team.directory(key)?;
        let assignment = Assignment::load(&directory)?;
        let state = ToolState::load(&directory, &assignment)?;

        Ok(json!({
            "collaborator": key,
            "granted": state.granted(),
            "requests": state.context()["requests"],
        }))
    }

    pub(crate) fn grant(&self, key: &str, name: &str) -> io::Result<Value> {
        let (directory, _lock) = self.lock(key)?;
        let mut state = Self::state(&directory)?;

        let changed = state.grant(&directory, name.trim())?;

        Self::notify(&directory, "grant", name);

        Ok(json!({
            "collaborator": key,
            "tool": name,
            "status": if changed { "granted" } else { "already_granted" },
        }))
    }

    pub(crate) fn revoke(&self, key: &str, name: &str) -> io::Result<Value> {
        let (directory, _lock) = self.lock(key)?;
        let mut state = Self::state(&directory)?;

        let changed = state.revoke(&directory, name.trim())?;

        Self::notify(&directory, "revoke", name);

        Ok(json!({
            "collaborator": key,
            "tool": name,
            "status": if changed { "revoked" } else { "not_granted" },
        }))
    }

    pub(crate) fn decline(&self, key: &str, name: &str) -> io::Result<Value> {
        let (directory, _lock) = self.lock(key)?;
        let mut state = Self::state(&directory)?;

        state.decline(&directory, name.trim())?;

        Self::notify(&directory, "decline", name);

        Ok(json!({
            "collaborator": key,
            "tool": name,
            "status": "declined",
        }))
    }

    fn lock(&self, key: &str) -> io::Result<(PathBuf, DirectoryLock)> {
        let directory = self.team.directory(key)?;
        let lock = DirectoryLock::tool_administration(&directory)?;

        Ok((directory, lock))
    }

    fn state(directory: &Path) -> io::Result<ToolState> {
        let assignment = Assignment::load(directory)?;

        ToolState::load(directory, &assignment)
    }

    fn notify(directory: &Path, operation: &str, name: &str) {
        if let Err(error) = Attention::notify(
            directory,
            "permission",
            &format!("{operation}:{}", name.trim()),
        ) {
            eprintln!("attention notification failed: {error}");
        }
    }
}
