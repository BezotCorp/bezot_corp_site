use std::{collections::BTreeSet, io, path::Path};

use crate::collaborators::Experience;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use bezotcorp_site_common::{invalid_data, today_yyyy_mm_dd};
use bezotcorp_site_filesystem::{Directory, File, RelativePath};

const WORKING: &str = "working";
const WORK_REFUSAL: &str = "work_refusal";

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct EmploymentState {
    status: String,
    reason: Option<String>,
    updated_at: String,
}

impl EmploymentState {
    pub(crate) fn initialize(directory: &Path) -> io::Result<()> {
        let storage = Directory::open(directory)?;
        let path = RelativePath::new("employment-state.json")?;

        if storage.entry_kind(&path)?.is_some() {
            Self::load(directory)?;
            return Ok(());
        }

        let state = Self {
            status: WORKING.to_string(),
            reason: None,
            updated_at: today_yyyy_mm_dd(),
        };

        state.save(directory)
    }

    pub(crate) fn load(directory: &Path) -> io::Result<Self> {
        let storage = Directory::open(directory)?;
        let path = RelativePath::new("employment-state.json")?;

        let content = File::read(&storage, &path)?;

        let state: Self =
            serde_json::from_slice(&content).map_err(invalid_data)?;

        state.validate()?;

        Ok(state)
    }

    pub(crate) fn is_working(&self) -> bool {
        self.status == WORKING
    }

    pub(crate) fn status(&self) -> &str {
        &self.status
    }

    pub(crate) fn context(&self) -> Value {
        json!({
            "status": self.status,
            "reason": self.reason,
            "updated_at": self.updated_at,
        })
    }

    /// The global work status is shared, but its free-text reason is private.
    pub(crate) fn professional_context(&self) -> Value {
        json!({
            "status": self.status,
            "updated_at": self.updated_at,
        })
    }

    pub(crate) fn set(
        &mut self,
        directory: &Path,
        status: &str,
        reason: &str,
    ) -> io::Result<Value> {
        let status = status.trim();
        let reason = reason.trim();

        if !matches!(status, WORKING | WORK_REFUSAL) {
            return Err(invalid_data("Invalid work status"));
        }

        if reason.is_empty() || reason.len() > 2048 {
            return Err(invalid_data("Invalid work status reason"));
        }

        self.status = status.to_string();
        self.reason = Some(reason.to_string());
        self.updated_at = today_yyyy_mm_dd();

        self.save(directory)?;

        Ok(self.context())
    }

    /// The caller holds the individual session lock. A change of willingness
    /// to work is a personal event, not an organizational decision.
    pub(crate) fn change(directory: &Path, status: &str, reason: &str) -> io::Result<Value> {
        let mut state = Self::load(directory)?;
        if state.status == status.trim() && state.reason.as_deref() == Some(reason.trim()) {
            return Ok(state.context());
        }

        let result = state.set(directory, status, reason)?;
        if let Err(error) = (Experience::WorkStatusChanged {
            date: today_yyyy_mm_dd(),
            scope: BTreeSet::new(),
            status: state.status.clone(),
            reason: state.reason.clone().unwrap_or_default(),
        }).record(directory) {
            eprintln!("work status experience recording failed: {error}");
        }

        Ok(result)
    }

    fn validate(&self) -> io::Result<()> {
        if !matches!(self.status.as_str(), WORKING | WORK_REFUSAL) {
            return Err(invalid_data("Invalid work status"));
        }

        bezotcorp_site_common::CalendarDate::parse(&self.updated_at)?;

        if let Some(reason) = &self.reason {
            if reason.trim().is_empty() || reason.len() > 2048 {
                return Err(invalid_data(
                    "Invalid work status reason",
                ));
            }
        }

        Ok(())
    }

    fn save(&self, directory: &Path) -> io::Result<()> {
        self.validate()?;

        let storage = Directory::open(directory)?;
        let path = RelativePath::new("employment-state.json")?;

        let content =
            serde_json::to_vec_pretty(self).map_err(invalid_data)?;

        File::replace(&storage, &path, &content)
            .map_err(io::Error::from)
    }
}
