use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    io,
};

use bezotcorp_site_common::{CalendarDate, Timestamp};
use serde_json::Value;

use crate::operations::{AssignmentKind, CollaboratorAccess, Justification};
use crate::{GraphDocument, NodeId, Transaction, TypeqlLiteral};

/// Responsibilities looked up by one query.
const RESPONSIBILITY_PAGE: usize = 32;

/// Fields telling who holds something, and in which organization.
const HOLDER: &str = "\"organization_id\": $org.graph-id, \
     \"organization\": $org.display-name, \
     \"collaborator_id\": $person.graph-id, \
     \"collaborator\": $person.collaborator-key";

/// The only place where permissions are resolved. Every consumer, session,
/// administration or audit, goes through these queries.
pub struct AuthorizationOperations<'a> {
    transaction: &'a Transaction,
}

impl<'a> AuthorizationOperations<'a> {
    pub fn new(transaction: &'a Transaction) -> Self {
        Self { transaction }
    }

    /// What is held in each organization, with every valid source of every
    /// permission, suspended ones included and marked. Without an
    /// organization or a collaborator, all of them.
    ///
    /// Each path of the graph is followed once: from the assignments to the
    /// responsibilities, then from these to the permissions they require.
    pub async fn resolve(
        &self,
        organization: Option<NodeId>,
        collaborator: Option<NodeId>,
        date: &CalendarDate,
        instant: Timestamp,
    ) -> Result<Vec<CollaboratorAccess>, Box<dyn Error>> {
        let scope = Self::scope(organization, collaborator);
        let suspensions = self.suspensions(&scope, instant).await?;
        let mut accesses = BTreeMap::new();

        for document in self.positions(organization, collaborator, date).await? {
            let position = document.text("position")?.to_string();

            Self::access(&mut accesses, &document)?
                .positions
                .insert(position);
        }

        let carried = self.carried_responsibilities(&scope, date).await?;
        let required = self.required_permissions(&carried, date).await?;

        for (source, document) in &carried {
            let responsibility = document.text("responsibility")?;
            let access = Self::access(&mut accesses, document)?;

            access.responsibilities.insert(responsibility.to_string());

            for permission in required
                .get(&document.node_id("responsibility_id")?)
                .into_iter()
                .flatten()
            {
                Self::justify(access, &suspensions, *source, document, permission)?;
            }
        }

        for document in self.individual_permissions(&scope, date).await? {
            Self::justify(
                Self::access(&mut accesses, &document)?,
                &suspensions,
                AssignmentKind::Permission,
                &document,
                document.text("permission")?,
            )?;
        }

        Ok(accesses.into_values().collect())
    }

    pub async fn effective_permissions(
        &self,
        organization: NodeId,
        collaborator: NodeId,
        date: &CalendarDate,
        instant: Timestamp,
    ) -> Result<Vec<String>, Box<dyn Error>> {
        let permissions = self
            .resolve(Some(organization), Some(collaborator), date, instant)
            .await?
            .into_iter()
            .flat_map(|access| access.justifications)
            .filter(|justification| !justification.is_suspended())
            .map(|justification| justification.permission)
            .collect::<BTreeSet<_>>();

        Ok(permissions.into_iter().collect())
    }

    pub async fn require(
        &self,
        organization: NodeId,
        collaborator: NodeId,
        permission: &str,
        date: &CalendarDate,
        instant: Timestamp,
    ) -> Result<(), Box<dyn Error>> {
        let effective = self
            .effective_permissions(organization, collaborator, date, instant)
            .await?;

        if effective.iter().any(|name| name == permission) {
            return Ok(());
        }

        Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("This operation requires the permission {permission} in the organization"),
        )
        .into())
    }

    /// Positions currently held.
    pub async fn positions(
        &self,
        organization: Option<NodeId>,
        collaborator: Option<NodeId>,
        date: &CalendarDate,
    ) -> Result<Vec<GraphDocument>, Box<dyn Error>> {
        let documents = self.transaction
            .documents(&format!(
                "match {} {} {} \
                 fetch {{ {HOLDER}, \
                 \"assignment_id\": $assignment.graph-id, \
                 \"starts_at\": $assignment.starts-at, \
                 \"ends_at\": $assignment.ends-at, \
                 \"revoked_at\": $assignment.revoked-at, \
                 \"position_id\": $position.graph-id, \
                 \"position\": $position.display-name }};",
                Self::scope(organization, collaborator),
                Self::active_assignment(AssignmentKind::Position, date),
                Self::position_membership(date),
            ))
            .await?;

        let mut seen = BTreeSet::new();
        let mut positions = Vec::new();
        for document in documents {
            if seen.insert(document.edge_id("assignment_id")?) {
                positions.push(document);
            }
        }
        Ok(positions)
    }

    /// Suspensions of a collaborator, lifted ones included.
    pub async fn suspension_history(
        &self,
        organization: NodeId,
        collaborator: NodeId,
    ) -> Result<Vec<Value>, Box<dyn Error>> {
        let documents = self
            .transaction
            .documents(&format!(
                "match {} \
                 $suspension isa access-suspension, \
                 links (organization: $org, collaborator: $person), \
                 has suspended-at $since; \
                 try {{ $suspension links (permission: $permission); \
                 $permission has permission-name $name; }}; \
                 sort $since; \
                 fetch {{ \"id\": $suspension.graph-id, \"permission\": $name, \
                 \"suspended_at\": $since, \"restored_at\": $suspension.restored-at, \
                 \"reason\": $suspension.security-reason }};",
                Self::scope(Some(organization), Some(collaborator)),
            ))
            .await?;

        Ok(documents
            .into_iter()
            .map(GraphDocument::into_value)
            .collect())
    }

    /// Responsibilities currently carried and where they come from, whether
    /// or not they require a permission.
    async fn carried_responsibilities(
        &self,
        scope: &str,
        date: &CalendarDate,
    ) -> Result<Vec<(AssignmentKind, GraphDocument)>, Box<dyn Error>> {
        let mut responsibilities = Vec::new();

        for (kind, path, position) in [
            (
                AssignmentKind::Position,
                Self::position_path(date),
                ", \"position\": $position.display-name",
            ),
            (AssignmentKind::Responsibility, String::new(), ""),
        ] {
            let documents = self
                .transaction
                .documents(&format!(
                    "match {scope} {} {path} \
                     fetch {{ {HOLDER}, \
                     \"assignment_id\": $assignment.graph-id, \
                     \"responsibility_id\": $responsibility.graph-id, \
                     \"responsibility\": $responsibility.display-name{position} }};",
                    Self::active_assignment(kind, date),
                ))
                .await?;

            responsibilities.extend(documents.into_iter().map(|document| (kind, document)));
        }

        Ok(responsibilities)
    }

    /// Permissions required by these responsibilities, and only by them.
    async fn required_permissions(
        &self,
        carried: &[(AssignmentKind, GraphDocument)],
        date: &CalendarDate,
    ) -> Result<BTreeMap<NodeId, BTreeSet<String>>, Box<dyn Error>> {
        let identifiers = carried
            .iter()
            .map(|(_, document)| document.node_id("responsibility_id"))
            .collect::<io::Result<BTreeSet<_>>>()?
            .into_iter()
            .collect::<Vec<_>>();
        let mut permissions = BTreeMap::<_, BTreeSet<_>>::new();

        for page in identifiers.chunks(RESPONSIBILITY_PAGE) {
            let selection = match page {
                [id] => format!(
                    "$responsibility has graph-id {};",
                    TypeqlLiteral::node(*id),
                ),
                _ => {
                    let alternatives = page
                        .iter()
                        .map(|id| {
                            format!(
                                "{{ $responsibility has graph-id {}; }}",
                                TypeqlLiteral::node(*id),
                            )
                        })
                        .collect::<Vec<_>>();

                    format!("{};", alternatives.join(" or "))
                }
            };

            let documents = self
                .transaction
                .documents(&format!(
                    "match $responsibility isa responsibility; {selection} {} \
                     $permission has permission-name $name; \
                     fetch {{ \"responsibility_id\": $responsibility.graph-id, \
                     \"permission\": $name }};",
                    Self::permission_path(date),
                ))
                .await?;

            for document in documents {
                permissions
                    .entry(document.node_id("responsibility_id")?)
                    .or_default()
                    .insert(document.text("permission")?.to_string());
            }
        }

        Ok(permissions)
    }

    async fn individual_permissions(
        &self,
        scope: &str,
        date: &CalendarDate,
    ) -> Result<Vec<GraphDocument>, Box<dyn Error>> {
        self.transaction
            .documents(&format!(
                "match {scope} {} $permission has permission-name $name; \
                 fetch {{ {HOLDER}, \
                 \"assignment_id\": $assignment.graph-id, \"permission\": $name }};",
                Self::active_assignment(AssignmentKind::Permission, date),
            ))
            .await
    }

    fn access<'b>(
        accesses: &'b mut BTreeMap<(NodeId, NodeId), CollaboratorAccess>,
        document: &GraphDocument,
    ) -> io::Result<&'b mut CollaboratorAccess> {
        let organization_id = document.node_id("organization_id")?;
        let collaborator_id = document.node_id("collaborator_id")?;
        let organization = document.text("organization")?;
        let collaborator = document.text("collaborator")?;

        Ok(accesses
            .entry((organization_id, collaborator_id))
            .or_insert_with(|| CollaboratorAccess {
                organization_id,
                organization: organization.to_string(),
                collaborator_id,
                collaborator: collaborator.to_string(),
                positions: BTreeSet::new(),
                responsibilities: BTreeSet::new(),
                justifications: Vec::new(),
            }))
    }

    fn justify(
        access: &mut CollaboratorAccess,
        suspensions: &BTreeSet<(NodeId, NodeId, Option<String>)>,
        source: AssignmentKind,
        document: &GraphDocument,
        permission: &str,
    ) -> io::Result<()> {
        let suspended = [None, Some(permission.to_string())]
            .into_iter()
            .any(|target| {
                suspensions.contains(&(access.organization_id, access.collaborator_id, target))
            });

        let justification = Justification {
            organization_id: access.organization_id,
            collaborator_id: access.collaborator_id,
            permission: permission.to_string(),
            source,
            assignment_id: document.edge_id("assignment_id")?,
            position: document.optional_text("position")?.map(str::to_string),
            responsibility: document
                .optional_text("responsibility")?
                .map(str::to_string),
            suspended,
        };

        // The same position can be reached through several services.
        if !access.justifications.contains(&justification) {
            access.justifications.push(justification);
        }

        Ok(())
    }

    async fn suspensions(
        &self,
        scope: &str,
        instant: Timestamp,
    ) -> Result<BTreeSet<(NodeId, NodeId, Option<String>)>, Box<dyn Error>> {
        let instant = TypeqlLiteral::datetime(instant);

        self.transaction
            .documents(&format!(
                "match {scope} \
                 $suspension isa access-suspension, \
                 links (organization: $org, collaborator: $person), \
                 has suspended-at $since; $since <= {instant}; \
                 not {{ $suspension has restored-at $restored; $restored <= {instant}; }}; \
                 try {{ $suspension links (permission: $permission); \
                 $permission has permission-name $name; }}; \
                 fetch {{ \"organization_id\": $org.graph-id, \
                 \"collaborator_id\": $person.graph-id, \"permission\": $name }};"
            ))
            .await?
            .into_iter()
            .map(|document| {
                Ok((
                    document.node_id("organization_id")?,
                    document.node_id("collaborator_id")?,
                    document.optional_text("permission")?.map(str::to_string),
                ))
            })
            .collect()
    }

    fn scope(organization: Option<NodeId>, collaborator: Option<NodeId>) -> String {
        let identified = |id: Option<NodeId>| match id {
            Some(id) => format!(", has graph-id {}", TypeqlLiteral::node(id)),
            None => String::new(),
        };

        format!(
            "$org isa organization{}; $person isa collaborator{};",
            identified(organization),
            identified(collaborator),
        )
    }

    fn active_assignment(kind: AssignmentKind, date: &CalendarDate) -> String {
        let kind = kind.as_str();

        format!(
            "$assignment isa {kind}-assignment, \
             links (organization: $org, collaborator: $person, {kind}: ${kind}); {}",
            Self::active("assignment", date),
        )
    }

    /// The last day is included; a revocation applies from its own day.
    fn active(variable: &str, date: &CalendarDate) -> String {
        let date = TypeqlLiteral::date(date);

        format!(
            "${variable} has starts-at ${variable}-start; \
             ${variable}-start <= {date}; \
             not {{ ${variable} has ends-at ${variable}-end; ${variable}-end < {date}; }}; {}",
            Self::unrevoked(variable, date.to_string().as_str()),
        )
    }

    fn unrevoked(variable: &str, date: &str) -> String {
        format!(
            "not {{ ${variable} has revoked-at ${variable}-revocation; \
             ${variable}-revocation <= {date}; }};"
        )
    }

    /// From a position held to its responsibilities, inside the
    /// organization and without those excluded for that very assignment.
    pub(crate) fn structural_link(variable: &str, day: &str) -> String {
        format!(
            "${variable} has created-at ${variable}-created; \
             ${variable}-created <= {day}T23:59:59.999999999+00:00; {}",
            Self::unrevoked(variable, day),
        )
    }

    pub(crate) fn position_membership(date: &CalendarDate) -> String {
        let day = TypeqlLiteral::date(date).to_string();
        format!(
            "$in-organization isa organization-service, links (organization: $org, service: $service); {} \
             $in-service isa service-position, links (service: $service, position: $position); {}",
            Self::structural_link("in-organization", &day),
            Self::structural_link("in-service", &day),
        )
    }

    fn position_path(date: &CalendarDate) -> String {
        let day = TypeqlLiteral::date(date).to_string();

        format!(
            "{} $in-position isa position-responsibility, links (position: $position, responsibility: $responsibility); {} \
             not {{ $exclusion isa responsibility-exclusion, \
             links (assignment: $assignment, responsibility: $responsibility); {} }};",
            Self::position_membership(date),
            Self::structural_link("in-position", &day),
            Self::active("exclusion", date),
        )
    }

    fn permission_path(date: &CalendarDate) -> String {
        format!(
            "$mapping isa responsibility-permission, \
             links (responsibility: $responsibility, permission: $permission); {}",
            Self::structural_link("mapping", &TypeqlLiteral::date(date).to_string()),
        )
    }
}
