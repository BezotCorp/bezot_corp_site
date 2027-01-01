use std::{fs, io, path::Path};

use bezotcorp_common_graph::{
    AssignmentOperations, AuthorizationOperations, EdgeId, GraphDocument, NodeId, ValidityPeriod,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use bezotcorp_site_common::{CalendarDate, invalid_data};
use bezotcorp_site_filesystem::{Directory, File, RelativePath};

use crate::administration::Administration;
use crate::collaborators::{AccessSnapshot, DirectoryLock, Experience, Registry};
use crate::graph::Graph;
use crate::invalid_input::invalid_input;

const JOURNAL: &str = "assignment-transition.json";
const MAXIMUM_BYTES: usize = 16384;

/// Change of position of a collaborator.
///
/// The graph changes in a single transaction. The experience the collaborator
/// keeps of it is written afterwards, in their directory for that
/// organization: the journal, created there first, names the new assignment
/// so that an interrupted change is either finished, if the graph knows that
/// assignment, or forgotten.
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AssignmentTransition {
    assignment_id: EdgeId,
    organization_id: NodeId,
    collaborator_id: NodeId,
    position_id: NodeId,
    date: CalendarDate,
    organization: String,
    previous_role: String,
    role: String,
}

impl AssignmentTransition {
    /// Replaces the given position assignments, or the only one held when
    /// none is given.
    pub(crate) fn change(
        registry: &Registry,
        administration: &Administration<'_>,
        key: &str,
        position: NodeId,
        replaced: &[EdgeId],
        starts_at: Option<CalendarDate>,
        ends_at: Option<CalendarDate>,
    ) -> io::Result<Value> {
        administration.authorize()?;
        let graph = registry.graph()?;
        let collaborator = registry.collaborator_id(key)?;
        let organization = administration.organization();
        let personal = registry.directory(key)?;
        let today = Administration::today()?;
        let period = ValidityPeriod::new(starts_at.unwrap_or_else(|| today.clone()), ends_at)?;
        period.require_not_before(&today)?;

        fs::create_dir_all(&personal)?;

        let directory = registry.professional_directory(key, organization)?;

        let lock = DirectoryLock::tool_administration(&directory)?;

        Self::recover_locked(graph, &directory, organization, collaborator)?;

        let held = graph.read(async |transaction| {
            AuthorizationOperations::new(transaction)
                .positions(Some(organization), Some(collaborator), period.starts_at())
                .await
        })?;

        let selected = Self::select(&held, replaced)?;

        if let [current] = selected.as_slice()
            && current.node_id("position_id")? == position
            && current.optional_date("ends_at")?.as_ref() == period.ends_at()
            && current.optional_date("revoked_at")?.is_none()
        {
            return Ok(json!({
                "collaborator": key,
                "organization_id": organization,
                "position": current.text("position")?,
                "status": "unchanged",
            }));
        }

        let identifiers = selected
            .iter()
            .map(|current| current.edge_id("assignment_id"))
            .collect::<io::Result<Vec<_>>>()?;

        let transition = Self {
            assignment_id: EdgeId::new(),
            organization_id: organization,
            collaborator_id: collaborator,
            position_id: position,
            date: period.starts_at().clone(),
            organization: selected
                .first()
                .map(|current| current.text("organization"))
                .transpose()?
                .unwrap_or_default()
                .to_string(),
            previous_role: selected
                .iter()
                .map(|current| current.text("position"))
                .collect::<io::Result<Vec<_>>>()?
                .join(", "),
            role: registry.position(organization, position)?.role(),
        };

        transition.save(&directory)?;

        let result =
            administration.decide(key, "assignment", "assign", async |transaction, act| {
                AssignmentOperations::new(transaction)
                    .replace_positions_no_retroactive_date(
                        act,
                        transition.assignment_id,
                        collaborator,
                        &identifiers,
                        position,
                        &period,
                        &today,
                    )
                    .await
            });

        // Even after an error, only the graph tells whether it was committed.
        let recovered = Self::recover_locked(graph, &directory, organization, collaborator);

        result?;

        if let Err(error) = recovered {
            eprintln!("position change experience postponed: {error}");
        }

        let access = AccessSnapshot::load(graph, organization, collaborator)?;

        let result = Ok(json!({
            "collaborator": key,
            "organization_id": organization,
            "assignment_id": transition.assignment_id,
            "previous_position": transition.previous_role,
            "position": transition.role,
            "professional": access.professional(),
            "permissions": access.effective(),
            "effective_from": period.starts_at(),
            "status": "changed",
        }));

        drop(lock);
        result
    }

    /// Finishes a change interrupted after its commit. Another process
    /// changing the position right now takes care of it itself.
    pub(crate) fn recover(
        graph: &Graph,
        directory: &Path,
        organization: NodeId,
        collaborator: NodeId,
    ) -> io::Result<()> {
        match DirectoryLock::tool_administration(directory) {
            Ok(_lock) => Self::recover_locked(graph, directory, organization, collaborator),
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => Ok(()),
            Err(error) => Err(error),
        }
    }

    fn recover_locked(
        graph: &Graph,
        directory: &Path,
        organization: NodeId,
        collaborator: NodeId,
    ) -> io::Result<()> {
        let storage = Directory::open(directory)?;
        let path = RelativePath::new(JOURNAL)?;

        if storage.entry_kind(&path)?.is_none() {
            return Ok(());
        }

        let content = File::read(&storage, &path)?;

        if content.len() > MAXIMUM_BYTES {
            return Err(invalid_data("Assignment transition exceeds storage limit"));
        }

        let transition: Self = serde_json::from_slice(&content).map_err(invalid_data)?;

        if transition.organization_id != organization || transition.collaborator_id != collaborator
        {
            return Err(invalid_data(
                "Assignment transition journal belongs to another collaborator or organization",
            ));
        }

        let committed = graph.read(async |transaction| {
            AssignmentOperations::new(transaction)
                .position_assignment_exists(
                    organization,
                    collaborator,
                    transition.position_id,
                    transition.assignment_id,
                    &transition.date,
                )
                .await
        })?;

        if committed {
            transition.experience().record(directory)?;
        }

        fs::remove_file(directory.join(JOURNAL))
    }

    fn select<'b>(
        held: &'b [GraphDocument],
        replaced: &[EdgeId],
    ) -> io::Result<Vec<&'b GraphDocument>> {
        if replaced.is_empty() {
            return match held {
                [] => Err(invalid_input(
                    "The collaborator holds no position to replace in this organization",
                )),
                [current] => Ok(vec![current]),
                _ => Err(invalid_input(
                    "The collaborator holds several positions; choose with --replace",
                )),
            };
        }

        if replaced
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len()
            != replaced.len()
        {
            return Err(invalid_input("Duplicate position assignment in --replace"));
        }

        replaced
            .iter()
            .map(|id| {
                for current in held {
                    if current.edge_id("assignment_id")? == *id {
                        return Ok(current);
                    }
                }

                Err(io::Error::new(
                    io::ErrorKind::NotFound,
                    format!("Position assignment not held in this organization: {id}"),
                ))
            })
            .collect()
    }

    fn experience(&self) -> Experience {
        Experience::AssignmentChanged {
            operation_id: Some(self.assignment_id.to_string()),
            date: self.date.as_str().to_string(),
            previous_organization: self.organization.clone(),
            previous_role: self.previous_role.clone(),
            previous_profile: None,
            organization: self.organization.clone(),
            role: self.role.clone(),
            profile: None,
        }
    }

    fn save(&self, directory: &Path) -> io::Result<()> {
        let storage = Directory::open(directory)?;
        let path = RelativePath::new(JOURNAL)?;
        let content = serde_json::to_vec_pretty(self).map_err(invalid_data)?;

        File::replace(&storage, &path, &content).map_err(io::Error::from)
    }
}
