use std::{
    io,
    path::{Path, PathBuf},
};

use serde_json::{json, Value};

use crate::collaborators::{
    Assignment, Attention, DirectoryLock, Registry, ToolState,
};

use crate::collaborators::assignment_transition::AssignmentTransition;

pub(crate) struct ToolAdministration<'a> {
    team: &'a Registry,
}

impl<'a> ToolAdministration<'a> {
    pub(crate) fn new(team: &'a Registry) -> Self {
        Self { team }
    }

    pub(crate) fn describe(
        &self,
        key: &str,
    ) -> io::Result<Value> {
        let (directory, _lock) = self.lock(key)?;
        let assignment = Assignment::load(&directory)?;

        let state =
            ToolState::load(&directory, assignment.profile())?;

        Ok(json!({
            "collaborator": key,
            "role": assignment.role(),
            "profile": assignment.profile().as_str(),
            "permissions": state.context(assignment.profile())?,
        }))
    }

    pub(crate) fn grant(
        &self,
        key: &str,
        name: &str,
    ) -> io::Result<Value> {
        let (directory, _lock) = self.lock(key)?;
        let assignment = Assignment::load(&directory)?;

        let mut state =
            ToolState::load(&directory, assignment.profile())?;

        let changed = state.grant(
            &directory,
            assignment.profile(),
            name.trim(),
        )?;

        Self::notify(&directory, "grant", name);

        Ok(json!({
            "collaborator": key,
            "tool": name,
            "status": if changed {
                "granted_individually"
            } else {
                "already_available"
            },
        }))
    }

    pub(crate) fn revoke(
        &self,
        key: &str,
        name: &str,
    ) -> io::Result<Value> {
        let (directory, _lock) = self.lock(key)?;
        let assignment = Assignment::load(&directory)?;

        let mut state =
            ToolState::load(&directory, assignment.profile())?;

        let changed = state.revoke(
            &directory,
            assignment.profile(),
            name.trim(),
        )?;

        Self::notify(&directory, "revoke", name);

        Ok(json!({
            "collaborator": key,
            "tool": name,
            "status": if changed {
                "revoked"
            } else {
                "not_individually_granted"
            },
        }))
    }

    pub(crate) fn decline(
        &self,
        key: &str,
        name: &str,
    ) -> io::Result<Value> {
        let (directory, _lock) = self.lock(key)?;
        let assignment = Assignment::load(&directory)?;

        let mut state =
            ToolState::load(&directory, assignment.profile())?;

        state.decline(
            &directory,
            assignment.profile(),
            name.trim(),
        )?;

        Self::notify(&directory, "decline", name);

        Ok(json!({
            "collaborator": key,
            "tool": name,
            "status": "declined",
        }))
    }

    fn lock(
        &self,
        key: &str,
    ) -> io::Result<(PathBuf, DirectoryLock)> {
        let directory = self.team.directory(key)?;

        let lock =
            DirectoryLock::tool_administration(&directory)?;

        AssignmentTransition::recover(&directory)?;

        Ok((directory, lock))
    }

    fn notify(
        directory: &Path,
        operation: &str,
        name: &str,
    ) {
        if let Err(error) = Attention::notify(
            directory,
            "permission",
            &format!("{operation}:{}", name.trim()),
        ) {
            eprintln!(
                "attention notification failed: {error}"
            );
        }
    }
}
