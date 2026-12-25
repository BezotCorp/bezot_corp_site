use std::{error::Error, io};

use bezotcorp_site_common::{CalendarDate, Timestamp, invalid_input};
use serde_json::{Value, json};

use crate::operations::{
    AdministrativeAct, AssignmentKind, DecisionOperations, OrganizationalOperations,
    ValidityPeriod,
};
use crate::{EdgeId, GraphDocument, NodeId, Transaction, TypeqlLiteral};

/// Attribution of positions, responsibilities and permissions to the
/// collaborators of an organization. Nothing is ever deleted: attributions
/// end or are revoked. They do not depend on contracts.
pub struct AssignmentOperations<'a> {
    transaction: &'a Transaction,
}

impl<'a> AssignmentOperations<'a> {
    pub fn new(transaction: &'a Transaction) -> Self {
        Self { transaction }
    }

    pub async fn assign(
        &self,
        act: &AdministrativeAct,
        kind: AssignmentKind,
        collaborator: NodeId,
        target: NodeId,
        period: &ValidityPeriod,
        date: &CalendarDate,
    ) -> Result<EdgeId, Box<dyn Error>> {
        let id = EdgeId::new();

        self.insert(act, kind, id, collaborator, target, period, date)
            .await?;

        Ok(id)
    }

    /// Replaces the given position assignments by a new one, in the
    /// transaction of the caller. Nothing else the collaborator holds is
    /// touched, and nothing of the replaced positions is copied.
    ///
    /// The caller chooses the identifier of the new assignment, which lets it
    /// find out later whether an interrupted change was committed.
    #[allow(clippy::too_many_arguments)]
    pub async fn replace_positions(
        &self,
        act: &AdministrativeAct,
        id: EdgeId,
        collaborator: NodeId,
        replaced: &[EdgeId],
        position: NodeId,
        period: &ValidityPeriod,
        date: &CalendarDate,
    ) -> Result<(), Box<dyn Error>> {
        if replaced.is_empty() {
            return Err(invalid_input("A position change must replace an assignment").into());
        }

        for previous in replaced {
            self.revoke_kind(act, AssignmentKind::Position, collaborator, *previous, date)
                .await?;
        }

        self.insert(
            act,
            AssignmentKind::Position,
            id,
            collaborator,
            position,
            period,
            date,
        )
        .await
    }

    /// Ends an assignment. `date` is the first day it no longer applies.
    pub async fn revoke(
        &self,
        act: &AdministrativeAct,
        collaborator: NodeId,
        id: EdgeId,
        date: &CalendarDate,
    ) -> Result<(), Box<dyn Error>> {
        for kind in AssignmentKind::ALL {
            match self.revoke_kind(act, kind, collaborator, id, date).await {
                Err(error) if Self::is_missing(error.as_ref()) => {}
                result => return result,
            }
        }

        Err(Self::missing("Revocable assignment not found"))
    }

    pub async fn exists(&self, id: EdgeId) -> Result<bool, Box<dyn Error>> {
        let id = TypeqlLiteral::edge(id);

        for kind in AssignmentKind::ALL {
            let found = self
                .transaction
                .documents(&format!(
                    "match $assignment isa {}-assignment, has graph-id {id}; \
                     fetch {{ \"id\": $assignment.graph-id }};",
                    kind.as_str(),
                ))
                .await?;

            if !found.is_empty() {
                return Ok(true);
            }
        }

        Ok(false)
    }

    /// Unrevoked assignments of the same target sharing at least one day with
    /// the period, with their `id`, `starts_at` and `ends_at`. Whether one of
    /// them is the very same assignment is for the caller to compare.
    pub async fn overlapping(
        &self,
        organization: NodeId,
        kind: AssignmentKind,
        collaborator: NodeId,
        target: NodeId,
        period: &ValidityPeriod,
    ) -> Result<Vec<GraphDocument>, Box<dyn Error>> {
        let kind = kind.as_str();
        let organization = TypeqlLiteral::node(organization);
        let person = TypeqlLiteral::node(collaborator);
        let target = TypeqlLiteral::node(target);

        self.transaction
            .documents(&format!(
                "match $org isa organization, has graph-id {organization}; \
                 $person isa collaborator, has graph-id {person}; \
                 $target isa {kind}, has graph-id {target}; \
                 $assignment isa {kind}-assignment, \
                 links (organization: $org, collaborator: $person, {kind}: $target); {} \
                 fetch {{ \"id\": $assignment.graph-id, \
                 \"starts_at\": $assignment.starts-at, \
                 \"ends_at\": $assignment.ends-at }};",
                period.overlap("assignment"),
            ))
            .await
    }

    /// Whether the target was ever assigned in the organization, to anyone.
    pub async fn was_ever_assigned(
        &self,
        organization: NodeId,
        kind: AssignmentKind,
        target: NodeId,
    ) -> Result<bool, Box<dyn Error>> {
        Ok(self.assignment_count(organization, kind, target).await? > 0)
    }

    /// Assignments of the target in the organization, revoked ones included:
    /// it only grows.
    async fn assignment_count(
        &self,
        organization: NodeId,
        kind: AssignmentKind,
        target: NodeId,
    ) -> Result<usize, Box<dyn Error>> {
        let kind = kind.as_str();
        let organization = TypeqlLiteral::node(organization);
        let target = TypeqlLiteral::node(target);

        Ok(self
            .transaction
            .documents(&format!(
                "match $org isa organization, has graph-id {organization}; \
                 $target isa {kind}, has graph-id {target}; \
                 $assignment isa {kind}-assignment, \
                 links (organization: $org, {kind}: $target); \
                 fetch {{ \"id\": $assignment.graph-id }};"
            ))
            .await?
            .len())
    }

    /// Everything a collaborator was given in an organization, past, present
    /// and future, with the exclusions attached to each position.
    pub async fn history(
        &self,
        organization: NodeId,
        collaborator: NodeId,
    ) -> Result<Value, Box<dyn Error>> {
        let organization = TypeqlLiteral::node(organization);
        let person = TypeqlLiteral::node(collaborator);
        let scope = format!(
            "$org isa organization, has graph-id {organization}; \
             $person isa collaborator, has graph-id {person};"
        );

        let mut assignments = Vec::new();

        for kind in AssignmentKind::ALL {
            let label = kind.as_str();
            let name = kind.name_attribute();

            let documents = self
                .transaction
                .documents(&format!(
                    "match {scope} $assignment isa {label}-assignment, \
                     links (organization: $org, collaborator: $person, {label}: $target), \
                     has created-at $created; \
                     sort $created; \
                     fetch {{ \"id\": $assignment.graph-id, \
                     \"target_id\": $target.graph-id, \"target\": $target.{name}, {} }};",
                    Self::dates("assignment"),
                ))
                .await?;

            for document in documents {
                let mut value = document.into_value();
                value["kind"] = json!(kind);
                assignments.push(value);
            }
        }

        let exclusions = self
            .transaction
            .documents(&format!(
                "match {scope} $assignment isa position-assignment, \
                 links (organization: $org, collaborator: $person); \
                 $exclusion isa responsibility-exclusion, \
                 links (assignment: $assignment, responsibility: $responsibility), \
                 has created-at $created; \
                 sort $created; \
                 fetch {{ \"id\": $exclusion.graph-id, \
                 \"assignment_id\": $assignment.graph-id, \
                 \"responsibility_id\": $responsibility.graph-id, \
                 \"responsibility\": $responsibility.display-name, \
                 \"reason\": $exclusion.decision-reason, {} }};",
                Self::dates("exclusion"),
            ))
            .await?
            .into_iter()
            .map(GraphDocument::into_value)
            .collect::<Vec<_>>();

        Ok(json!({
            "assignments": assignments,
            "exclusions": exclusions,
        }))
    }

    /// Exempts a collaborator from one mandatory responsibility of one
    /// position assignment, which must apply during that period. Other
    /// sources of that responsibility are left alone, and nobody can decide
    /// it for themselves.
    pub async fn exclude(
        &self,
        act: &AdministrativeAct,
        collaborator: NodeId,
        assignment: EdgeId,
        responsibility: NodeId,
        period: &ValidityPeriod,
        date: &CalendarDate,
    ) -> Result<EdgeId, Box<dyn Error>> {
        if act.author() == Some(collaborator) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "A collaborator cannot exempt themselves from a mandatory responsibility",
            )
            .into());
        }

        period.require_decided_at(date)?;

        // Same principle as the assignments: see `insert`.
        let rank = self.exclusion_count(assignment, responsibility).await?;
        let key = TypeqlLiteral::string(&format!(
            "exclusion/{assignment}/{responsibility}/{rank}",
        ))?;
        let id = EdgeId::new();
        let identifier = TypeqlLiteral::edge(id);
        let organization = TypeqlLiteral::node(act.organization());
        let person = TypeqlLiteral::node(collaborator);
        let assignment = TypeqlLiteral::edge(assignment);
        let responsibility = TypeqlLiteral::node(responsibility);
        let created = TypeqlLiteral::datetime(Timestamp::now());
        let attributed = TypeqlLiteral::date(date);
        let reason = TypeqlLiteral::string(act.reason())?;

        let matching = format!(
            "$org isa organization, has graph-id {organization}; \
             $person isa collaborator, has graph-id {person}; \
             $assignment isa position-assignment, \
             links (organization: $org, collaborator: $person, position: $position), \
             has graph-id {assignment}; {} \
             $responsibility isa responsibility, has graph-id {responsibility}; \
             $in-position isa position-responsibility, \
             links (position: $position, responsibility: $responsibility); \
             not {{ $in-position has revoked-at $detachment; }};",
            period.overlap("assignment"),
        );

        let repeated = self
            .transaction
            .documents(&format!(
                "match {matching} $exclusion isa responsibility-exclusion, \
                 links (assignment: $assignment, responsibility: $responsibility); {} \
                 fetch {{ \"id\": $exclusion.graph-id }};",
                period.overlap("exclusion"),
            ))
            .await?;

        if !repeated.is_empty() {
            return Err(Self::duplicate("This responsibility is already excluded"));
        }

        self.transaction
            .write_once(
                &format!(
                    "match {matching} insert $exclusion isa responsibility-exclusion, \
                     links (assignment: $assignment, responsibility: $responsibility), \
                     has graph-id {identifier}, has exclusive-key {key}, \
                     has created-at {created}, has attributed-at {attributed}, \
                     has decision-reason {reason}, {};",
                    period.attributes(),
                ),
                "Position assignment or mandatory responsibility not found for this period",
            )
            .await?;

        DecisionOperations::new(self.transaction)
            .record(act, "exclude", "responsibility-exclusion", &identifier)
            .await?;

        Ok(id)
    }

    pub async fn revoke_exclusion(
        &self,
        act: &AdministrativeAct,
        collaborator: NodeId,
        id: EdgeId,
        date: &CalendarDate,
    ) -> Result<(), Box<dyn Error>> {
        self.close(
            act,
            "revoke-exclusion",
            "responsibility-exclusion",
            &format!(
                "$assignment isa position-assignment, \
                 links (organization: $org, collaborator: $person); \
                 $person has graph-id {}; \
                 $record links (assignment: $assignment);",
                TypeqlLiteral::node(collaborator),
            ),
            id,
            date,
            "Revocable exclusion not found",
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    async fn insert(
        &self,
        act: &AdministrativeAct,
        kind: AssignmentKind,
        id: EdgeId,
        collaborator: NodeId,
        target: NodeId,
        period: &ValidityPeriod,
        date: &CalendarDate,
    ) -> Result<(), Box<dyn Error>> {
        period.require_decided_at(date)?;

        OrganizationalOperations::new(self.transaction)
            .require_assignable(act.organization(), kind, target)
            .await?;

        if let Some(previous) = self
            .overlapping(act.organization(), kind, collaborator, target, period)
            .await?
            .first()
        {
            return Err(Self::duplicate(&format!(
                "Already assigned during this period: {}",
                previous.edge_id("id")?,
            )));
        }

        // Two concurrent assignments of the same target take the same rank,
        // hence the same exclusive key, whatever their periods: only one is
        // committed, and the other is checked again after it.
        let label = kind.as_str();
        let rank = self
            .assignment_count(act.organization(), kind, target)
            .await?;
        let key = TypeqlLiteral::string(&format!(
            "{label}/{}/{target}/{rank}",
            act.organization(),
        ))?;
        let organization = TypeqlLiteral::node(act.organization());
        let person = TypeqlLiteral::node(collaborator);
        let target = TypeqlLiteral::node(target);
        let identifier = TypeqlLiteral::edge(id);
        let created = TypeqlLiteral::datetime(Timestamp::now());
        let attributed = TypeqlLiteral::date(date);

        self.transaction
            .write_once(
                &format!(
                    "match $org isa organization, has graph-id {organization}; \
                     $person isa collaborator, has graph-id {person}; \
                     $target isa {label}, has graph-id {target}; \
                     insert $assignment isa {label}-assignment, \
                     links (organization: $org, collaborator: $person, {label}: $target), \
                     has graph-id {identifier}, has exclusive-key {key}, \
                     has created-at {created}, has attributed-at {attributed}, {};",
                    period.attributes(),
                ),
                "Assignment participants not found",
            )
            .await?;

        DecisionOperations::new(self.transaction)
            .record(
                act,
                &format!("assign-{label}"),
                &format!("{label}-assignment"),
                &identifier,
            )
            .await
    }

    async fn revoke_kind(
        &self,
        act: &AdministrativeAct,
        kind: AssignmentKind,
        collaborator: NodeId,
        id: EdgeId,
        date: &CalendarDate,
    ) -> Result<(), Box<dyn Error>> {
        self.close(
            act,
            "revoke",
            &format!("{}-assignment", kind.as_str()),
            &format!(
                "$person isa collaborator, has graph-id {}; \
                 $record links (organization: $org, collaborator: $person);",
                TypeqlLiteral::node(collaborator),
            ),
            id,
            date,
            "Revocable assignment not found",
        )
        .await?;

        if kind == AssignmentKind::Position {
            for exclusion in self.open_exclusions(id, date).await? {
                self.revoke_exclusion(act, collaborator, exclusion, date)
                    .await?;
            }
        }

        Ok(())
    }

    /// Exclusions that would outlive the position assignment they concern.
    async fn open_exclusions(
        &self,
        assignment: EdgeId,
        date: &CalendarDate,
    ) -> Result<Vec<EdgeId>, Box<dyn Error>> {
        let assignment = TypeqlLiteral::edge(assignment);
        let date = TypeqlLiteral::date(date);

        self.transaction
            .documents(&format!(
                "match $assignment isa position-assignment, has graph-id {assignment}; \
                 $exclusion isa responsibility-exclusion, links (assignment: $assignment); \
                 not {{ $exclusion has revoked-at $revocation; }}; \
                 not {{ $exclusion has ends-at $end; $end < {date}; }}; \
                 fetch {{ \"id\": $exclusion.graph-id }};"
            ))
            .await?
            .iter()
            .map(|document| document.edge_id("id").map_err(Into::into))
            .collect()
    }

    async fn exclusion_count(
        &self,
        assignment: EdgeId,
        responsibility: NodeId,
    ) -> Result<usize, Box<dyn Error>> {
        let assignment = TypeqlLiteral::edge(assignment);
        let responsibility = TypeqlLiteral::node(responsibility);

        Ok(self
            .transaction
            .documents(&format!(
                "match $assignment isa position-assignment, has graph-id {assignment}; \
                 $responsibility isa responsibility, has graph-id {responsibility}; \
                 $exclusion isa responsibility-exclusion, \
                 links (assignment: $assignment, responsibility: $responsibility); \
                 fetch {{ \"id\": $exclusion.graph-id }};"
            ))
            .await?
            .len())
    }

    /// Marks a record as revoked, and keeps it. What already ended cannot be
    /// revoked, nor anything before the day it was decided.
    ///
    /// The key it receives instead of its own lets only one of several
    /// concurrent revocations be committed.
    #[allow(clippy::too_many_arguments)]
    async fn close(
        &self,
        act: &AdministrativeAct,
        decision: &str,
        relation: &str,
        scope: &str,
        id: EdgeId,
        date: &CalendarDate,
        missing: &str,
    ) -> Result<(), Box<dyn Error>> {
        let organization = TypeqlLiteral::node(act.organization());
        let identifier = TypeqlLiteral::edge(id);
        let closing = TypeqlLiteral::string(&format!("closed/{id}"))?;
        let date = TypeqlLiteral::date(date);
        let reason = TypeqlLiteral::string(act.reason())?;

        self.transaction
            .write_once(
                &format!(
                    "match $org isa organization, has graph-id {organization}; \
                     $record isa {relation}, has graph-id {identifier}, \
                     has exclusive-key $key; {scope} \
                     not {{ $record has revoked-at $previous; }}; \
                     not {{ $record has ends-at $end; $end < {date}; }}; \
                     $record has attributed-at $attribution; $attribution <= {date}; \
                     delete has $key of $record; \
                     insert $record has exclusive-key {closing}, \
                     has revoked-at {date}, has revocation-reason {reason};"
                ),
                missing,
            )
            .await?;

        DecisionOperations::new(self.transaction)
            .record(act, decision, relation, &identifier)
            .await
    }

    fn dates(variable: &str) -> String {
        format!(
            "\"starts_at\": ${variable}.starts-at, \"ends_at\": ${variable}.ends-at, \
             \"attributed_at\": ${variable}.attributed-at, \
             \"revoked_at\": ${variable}.revoked-at, \
             \"revocation_reason\": ${variable}.revocation-reason, \
             \"created_at\": ${variable}.created-at"
        )
    }

    fn is_missing(error: &(dyn Error + 'static)) -> bool {
        error
            .downcast_ref::<io::Error>()
            .is_some_and(|error| error.kind() == io::ErrorKind::NotFound)
    }

    fn missing(message: &str) -> Box<dyn Error> {
        io::Error::new(io::ErrorKind::NotFound, message).into()
    }

    fn duplicate(message: &str) -> Box<dyn Error> {
        io::Error::new(io::ErrorKind::AlreadyExists, message).into()
    }
}
