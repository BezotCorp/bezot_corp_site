use std::io;

use serde_json::{json, Value};

use crate::collaborators::{
    Assignment, DirectoryLock, Registry, RoleProfile,
};
use crate::collaborators::assignment_transition::AssignmentTransition;

impl Registry {
    pub(crate) fn change_assignment(
        &self,
        key: &str,
        organization: &str,
        role: &str,
        profile: RoleProfile,
    ) -> io::Result<Value> {
        let directory = self.directory(key)?;
        let _lock = DirectoryLock::session(&directory)?;
        let _tool_lock = DirectoryLock::tool_administration(&directory)?;

        AssignmentTransition::recover(&directory)?;

        let previous = Assignment::load(&directory)?;

        let next = Assignment::new(
            organization.to_string(),
            role.to_string(),
            profile,
        )?;

        if previous.same_as(&next) {
            return Ok(json!({
                "collaborator": key,
                "organization": next.organization(),
                "role": next.role(),
                "profile": next.profile().as_str(),
                "status": "unchanged",
            }));
        }

        AssignmentTransition::begin(
            &directory,
            previous,
            next,
        )?;

        let next = Assignment::load(&directory)?;

        Ok(json!({
            "collaborator": key,
            "organization": next.organization(),
            "role": next.role(),
            "profile": next.profile().as_str(),
            "responsibilities": next
                .profile()
                .responsibilities(),
            "status": "changed",
        }))
    }
}
