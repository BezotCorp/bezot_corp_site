use std::io;

use serde_json::{json, Value};

use bezotcorp_site_common::today_yyyy_mm_dd;

use crate::collaborators::{
    Assignment, Attention, DirectoryLock, Experience, Registry,
    RoleProfile,
};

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

        next.replace(&directory)?;

        if let Err(error) = (Experience::AssignmentChanged {
            date: today_yyyy_mm_dd(),
            previous_organization:
                previous.organization().to_string(),
            previous_role: previous.role().to_string(),
            previous_profile:
                previous.profile().as_str().to_string(),
            organization: next.organization().to_string(),
            role: next.role().to_string(),
            profile: next.profile().as_str().to_string(),
        })
        .record(&directory)
        {
            eprintln!(
                "assignment experience recording failed: {error}"
            );
        }

        if let Err(error) = Attention::notify(
            &directory,
            "assignment",
            &format!(
                "{}:{}",
                next.profile().as_str(),
                next.role()
            ),
        ) {
            eprintln!(
                "assignment attention notification failed: {error}"
            );
        }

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
