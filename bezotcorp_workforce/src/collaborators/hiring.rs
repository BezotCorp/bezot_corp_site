use std::{fs, io};

use bezotcorp_common_graph::{
    AssignmentKind, AssignmentOperations, CollaboratorKind, CollaboratorOperations, NodeId,
    ValidityPeriod,
};
use serde_json::{Value, json};

use bezotcorp_site_common::CalendarDate;

use crate::administration::Administration;
use crate::collaborators::recruitment::Recruitment;
use crate::collaborators::{
    AssignmentTransition, DirectoryLock, EmploymentState, OrganizationCatalog, Registry,
};
use crate::invalid_input::invalid_input;

/// Recruitment of an artificial collaborator: identity and position in the
/// graph first, then the personal environment.
///
/// Running it again resumes an interrupted recruitment and duplicates
/// nothing.
pub(crate) struct Hiring<'a> {
    registry: &'a Registry,
    administration: &'a Administration<'a>,
    key: &'a str,
    model: &'a str,
}

impl<'a> Hiring<'a> {
    pub(crate) fn new(
        registry: &'a Registry,
        administration: &'a Administration<'a>,
        key: &'a str,
        model: &'a str,
    ) -> io::Result<Self> {
        if model.trim().is_empty() {
            return Err(invalid_input("Missing inference model"));
        }

        Ok(Self {
            registry,
            administration,
            key,
            model,
        })
    }

    /// Recruits the editor in chief, giving the organization the starting
    /// catalog if it does not have it. The position alone gives access to
    /// the editorial tools.
    pub(crate) fn editor_in_chief(&self) -> io::Result<Value> {
        let position = self.administration.execute(async |transaction, act| {
            OrganizationCatalog::new(transaction, act).install().await
        })?;

        self.run(position, None, None)
    }

    /// Without a start date, the position is held from today or since the
    /// recruitment that is resumed. An assignment that only overlaps the
    /// requested period is another decision, and is refused.
    pub(crate) fn run(
        &self,
        position: NodeId,
        starts_at: Option<CalendarDate>,
        ends_at: Option<CalendarDate>,
    ) -> io::Result<Value> {
        let organization = self.administration.organization();
        let today = Administration::today()?;
        let period =
            ValidityPeriod::new(starts_at.clone().unwrap_or_else(|| today.clone()), ends_at)?;
        let professional = self.registry.position(organization, position)?;

        let assignment = self.administration.execute(async |transaction, act| {
            let collaborator = CollaboratorOperations::new(transaction)
                .register(self.key, CollaboratorKind::ArtificialIntelligence)
                .await?;
            let assignments = AssignmentOperations::new(transaction);

            for held in assignments
                .overlapping(
                    organization,
                    AssignmentKind::Position,
                    collaborator,
                    position,
                    &period,
                )
                .await?
            {
                let held_from = held.date("starts_at")?;

                let same_start = match &starts_at {
                    Some(requested) => held_from == *requested,
                    None => held_from <= today,
                };

                if same_start
                    && held.optional_date("ends_at")?.as_ref() == period.ends_at()
                    && held.optional_date("revoked_at")?.is_none()
                {
                    return Ok(held.edge_id("id")?);
                }
            }

            assignments
                .assign_no_retroactive_date(
                    act,
                    AssignmentKind::Position,
                    collaborator,
                    position,
                    &period,
                    &today,
                )
                .await
        })?;

        let collaborator = self.registry.collaborator_id(self.key)?;
        let directory = self.registry.personal_directory(collaborator)?;

        fs::create_dir_all(&directory)?;

        let state_lock = DirectoryLock::session(&directory)?;

        AssignmentTransition::recover(
            self.registry.graph()?,
            &self
                .registry
                .professional_directory(self.key, organization)?,
            organization,
            collaborator,
        )?;
        EmploymentState::initialize(&directory)?;

        let (identity, persona) =
            Recruitment::recover_or_generate(&directory, self.model, &professional)?;

        let result = Ok(json!({
            "collaborator": self.key,
            "identity": identity,
            "persona": persona,
            "assignment": {
                "id": assignment,
                "organization_id": organization,
                "professional": professional,
            },
        }));

        drop(state_lock);
        result
    }
}
