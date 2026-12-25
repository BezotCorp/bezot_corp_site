use std::{fs, io, path::Path};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use bezotcorp_site_common::{
    invalid_data, new_uuid, today_yyyy_mm_dd,
};
use bezotcorp_site_filesystem::{Directory, File, RelativePath};

use crate::collaborators::{
    Assignment, Attention, CalendarDate, DirectoryLock, Experience, RoleProfile, ToolState,
};

const JOURNAL: &str = "assignment-transition.json";
const MAXIMUM_BYTES: usize = 16384;

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AssignmentTransition {
    operation_id: String,
    date: String,
    previous: Assignment,
    next: Assignment,
}

impl AssignmentTransition {
    pub(crate) fn change(
        directory: &Path,
        key: &str,
        organization: &str,
        role: &str,
        profile: RoleProfile,
    ) -> io::Result<Value> {
        let _lock = DirectoryLock::session(directory)?;
        let _tool_lock = DirectoryLock::tool_administration(directory)?;

        Self::recover(directory)?;

        let previous = Assignment::load(directory)?;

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

        Self::begin(
            directory,
            previous,
            next,
        )?;

        let next = Assignment::load(directory)?;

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

    // The caller must hold the tool administration lock.
    // Creating a transition additionally requires the session lock.
    pub(crate) fn begin(
        directory: &Path,
        previous: Assignment,
        next: Assignment,
    ) -> io::Result<()> {
        let storage = Directory::open(directory)?;
        let path = RelativePath::new(JOURNAL)?;

        if storage.entry_kind(&path)?.is_some() {
            return Err(io::Error::other(
                "An assignment transition is already pending",
            ));
        }

        ToolState::load(directory, previous.profile())?;

        let transition = Self {
            operation_id: new_uuid(),
            date: today_yyyy_mm_dd(),
            previous,
            next,
        };

        transition.validate()?;

        let content = serde_json::to_vec_pretty(&transition)
            .map_err(invalid_data)?;

        if content.len() > MAXIMUM_BYTES {
            return Err(invalid_data(
                "Assignment transition exceeds storage limit",
            ));
        }

        File::replace(&storage, &path, &content)
            .map_err(io::Error::from)?;

        Self::recover(directory)
    }

    pub(crate) fn recover(
        directory: &Path,
    ) -> io::Result<()> {
        let storage = Directory::open(directory)?;
        let path = RelativePath::new(JOURNAL)?;

        if storage.entry_kind(&path)?.is_none() {
            return Ok(());
        }

        let content = File::read(&storage, &path)?;

        if content.len() > MAXIMUM_BYTES {
            return Err(invalid_data(
                "Assignment transition exceeds storage limit",
            ));
        }

        let transition: Self =
            serde_json::from_slice(&content).map_err(invalid_data)?;

        transition.validate()?;

        let current = Assignment::load(directory)?;

        if !current.same_as(&transition.previous)
            && !current.same_as(&transition.next)
        {
            return Err(invalid_data(
                "Assignment transition conflicts with current assignment",
            ));
        }

        // Reconcile permissions before installing the new assignment.
        // The reconciled state remains valid under the previous role.
        if current.same_as(&transition.previous) {
            let mut tools = ToolState::load(
                directory,
                transition.previous.profile(),
            )?;

            tools.reconcile_assignment(
                directory,
                transition.previous.profile(),
                transition.next.profile(),
            )?;

            transition.next.replace(directory)?;
        } else {
            ToolState::load(directory, transition.next.profile())?;
        }

        Experience::AssignmentChanged {
            operation_id: Some(transition.operation_id.clone()),
            date: transition.date,
            previous_organization:
                transition.previous.organization().to_string(),
            previous_role:
                transition.previous.role().to_string(),
            previous_profile:
                transition.previous.profile().as_str().to_string(),
            organization:
                transition.next.organization().to_string(),
            role:
                transition.next.role().to_string(),
            profile:
                transition.next.profile().as_str().to_string(),
        }
        .record(directory)?;

        Attention::notify(
            directory,
            "assignment",
            &transition.operation_id,
        )?;

        fs::remove_file(directory.join(JOURNAL))?;

        Ok(())
    }

    fn validate(&self) -> io::Result<()> {
        if self.operation_id.len() != 36
            || !self.operation_id.bytes().enumerate().all(
                |(index, byte)| {
                    if matches!(index, 8 | 13 | 18 | 23) {
                        byte == b'-'
                    } else {
                        byte.is_ascii_hexdigit()
                    }
                },
            )
        {
            return Err(invalid_data(
                "Invalid assignment transition identifier",
            ));
        }

        CalendarDate::parse(&self.date)?;
        self.previous.validate()?;
        self.next.validate()?;

        if self.previous.same_as(&self.next) {
            return Err(invalid_data(
                "Assignment transition does not change the assignment",
            ));
        }

        Ok(())
    }
}
