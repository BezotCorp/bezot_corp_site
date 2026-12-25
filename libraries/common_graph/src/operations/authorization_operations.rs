use std::{collections::BTreeSet, error::Error, io};

use bezotcorp_site_common::{CalendarDate, Timestamp};
use serde_json::Value;

use crate::{EdgeId, NodeId, Transaction, TypeqlLiteral};

pub struct AuthorizationOperations<'a> {
    transaction: &'a Transaction,
}

impl<'a> AuthorizationOperations<'a> {
    pub fn new(transaction: &'a Transaction) -> Self {
        Self { transaction }
    }

    pub async fn effective_permissions(
        &self,
        organization: NodeId,
        collaborator: NodeId,
        date: &CalendarDate,
        instant: Timestamp,
    ) -> Result<Vec<String>, Box<dyn Error>> {
        let organization = TypeqlLiteral::string(&organization.to_string())?;
        let collaborator = TypeqlLiteral::string(&collaborator.to_string())?;
        let date = TypeqlLiteral::date(date.as_str())?;
        let instant = TypeqlLiteral::datetime(&instant.to_string())?;
        let scope = format!(
            "$org isa organization, has graph-id {organization}; \
             $person isa collaborator, has graph-id {collaborator};"
        );
        let active = format!(
            "$assignment has starts-at $start, has attributed-at $at; \
             $start <= {date}; $at <= {date}; \
             not {{ $assignment has ends-at $end; $end < {date}; }}; \
             not {{ $assignment has revoked-at $revoked; $revoked <= {date}; }};"
        );
        let mapping = "$mapping (responsibility: $responsibility, permission: $permission) isa responsibility-permission;";
        let sources = [
            format!("$assignment (organization: $org, collaborator: $person, permission: $permission) isa permission-assignment; {active}"),
            format!("$assignment (organization: $org, collaborator: $person, responsibility: $responsibility) isa responsibility-assignment; {active} {mapping}"),
            format!("$assignment (organization: $org, collaborator: $person, position: $position) isa position-assignment; {active} \
                (organization: $org, service: $service) isa organization-service; \
                (service: $service, position: $position) isa service-position; \
                (position: $position, responsibility: $responsibility) isa position-responsibility; \
                not {{ $exclusion (assignment: $assignment, responsibility: $responsibility) isa responsibility-exclusion; \
                $exclusion has starts-at $es, has attributed-at $ea; $es <= {date}; $ea <= {date}; \
                not {{ $exclusion has ends-at $ee; $ee < {date}; }}; \
                not {{ $exclusion has revoked-at $er; $er <= {date}; }}; }}; {mapping}"),
        ];
        let suspension = format!(
            "$suspension (organization: $org, collaborator: $person) isa access-suspension, has suspended-at $since; \
             $since <= {instant}; \
             not {{ $suspension has restored-at $restored; $restored <= {instant}; }};"
        );
        let mut permissions = BTreeSet::new();
        for source in sources {
            let query = format!(
                "match {scope} {source} \
                 not {{ {suspension} not {{ $suspension (permission: $any); }}; }}; \
                 not {{ {suspension} $suspension (permission: $permission); }}; \
                 fetch {{ \"permission\": $permission.permission-name }};"
            );
            for document in self.transaction.documents(&query).await? {
                let name = document.get("permission").and_then(Value::as_str)
                    .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "Invalid permission document"))?;
                permissions.insert(name.to_owned());
            }
        }
        Ok(permissions.into_iter().collect())
    }

    pub async fn assign_position(&self, organization: NodeId, collaborator: NodeId, position: NodeId, starts: &CalendarDate, ends: Option<&CalendarDate>, attributed: &CalendarDate) -> Result<EdgeId, Box<dyn Error>> {
        self.assign("position", organization, collaborator, position, starts, ends, attributed).await
    }

    pub async fn assign_responsibility(&self, organization: NodeId, collaborator: NodeId, responsibility: NodeId, starts: &CalendarDate, ends: Option<&CalendarDate>, attributed: &CalendarDate) -> Result<EdgeId, Box<dyn Error>> {
        self.assign("responsibility", organization, collaborator, responsibility, starts, ends, attributed).await
    }

    pub async fn assign_permission(&self, organization: NodeId, collaborator: NodeId, permission: NodeId, starts: &CalendarDate, ends: Option<&CalendarDate>, attributed: &CalendarDate) -> Result<EdgeId, Box<dyn Error>> {
        self.assign("permission", organization, collaborator, permission, starts, ends, attributed).await
    }

    #[allow(clippy::too_many_arguments)]
    async fn assign(&self, kind: &str, organization: NodeId, collaborator: NodeId, target: NodeId, starts: &CalendarDate, ends: Option<&CalendarDate>, attributed: &CalendarDate) -> Result<EdgeId, Box<dyn Error>> {
        if ends.is_some_and(|end| end < starts) {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "Assignment ends before it starts").into());
        }
        let org = TypeqlLiteral::string(&organization.to_string())?;
        let person = TypeqlLiteral::string(&collaborator.to_string())?;
        let target = TypeqlLiteral::string(&target.to_string())?;
        let scope = if kind == "position" {
            "(organization: $org, service: $service) isa organization-service; (service: $service, position: $target) isa service-position;"
        } else { "" };
        let matching = format!("$org isa organization, has graph-id {org}; $person isa collaborator, has graph-id {person}; $target isa {kind}, has graph-id {target}; {scope}");
        if self.transaction.documents(&format!("match {matching} fetch {{ \"id\": $target.graph-id }};")).await?.is_empty() {
            return Err(io::Error::new(io::ErrorKind::NotFound, "Assignment participants not found in scope").into());
        }
        let id = EdgeId::new();
        let identifier = TypeqlLiteral::string(&id.to_string())?;
        let created = TypeqlLiteral::datetime(&Timestamp::now().to_string())?;
        let start = TypeqlLiteral::date(starts.as_str())?;
        let at = TypeqlLiteral::date(attributed.as_str())?;
        let end = match ends {
            Some(end) => format!(", has ends-at {}", TypeqlLiteral::date(end.as_str())?),
            None => String::new(),
        };
        self.transaction.execute(&format!("match {matching} insert $assignment (organization: $org, collaborator: $person, {kind}: $target) isa {kind}-assignment, has graph-id {identifier}, has created-at {created}, has starts-at {start}, has attributed-at {at}{end};")).await?;
        Ok(id)
    }

    pub async fn revoke_assignment(
        &self, organization: NodeId, collaborator: NodeId, id: EdgeId,
        date: &CalendarDate, reason: &str,
    ) -> Result<(), Box<dyn Error>> {
        let org = TypeqlLiteral::string(&organization.to_string())?;
        let person = TypeqlLiteral::string(&collaborator.to_string())?;
        let id = TypeqlLiteral::string(&id.to_string())?;
        let date = TypeqlLiteral::date(date.as_str())?;
        let reason = Self::reason(reason)?;
        for kind in ["position", "responsibility", "permission"] {
            let matching = format!(
                "$org isa organization, has graph-id {org}; \
                 $person isa collaborator, has graph-id {person}; \
                 $assignment (organization: $org, collaborator: $person) isa {kind}-assignment, \
                 has graph-id {id}, has attributed-at $at; $at <= {date}; \
                 not {{ $assignment has revoked-at $old; }};"
            );
            if !self.transaction.documents(&format!(
                "match {matching} fetch {{ \"id\": $assignment.graph-id }};"
            )).await?.is_empty() {
                self.transaction.execute(&format!(
                    "match {matching} insert $assignment has revoked-at {date}, has revocation-reason {reason};"
                )).await?;
                return Ok(());
            }
        }
        Err(io::Error::new(io::ErrorKind::NotFound, "Revocable assignment not found").into())
    }

    pub async fn suspend(
        &self, organization: NodeId, collaborator: NodeId,
        permission: Option<NodeId>, reason: &str,
    ) -> Result<EdgeId, Box<dyn Error>> {
        let org = TypeqlLiteral::string(&organization.to_string())?;
        let person = TypeqlLiteral::string(&collaborator.to_string())?;
        let reason = Self::reason(reason)?;
        let mut matching = format!(
            "$org isa organization, has graph-id {org}; \
             $person isa collaborator, has graph-id {person};"
        );
        let mut roles = String::from("organization: $org, collaborator: $person");
        if let Some(permission) = permission {
            let permission = TypeqlLiteral::string(&permission.to_string())?;
            matching.push_str(&format!(" $permission isa permission, has graph-id {permission};"));
            roles.push_str(", permission: $permission");
        }
        if self.transaction.documents(&format!(
            "match {matching} fetch {{ \"id\": $person.graph-id }};"
        )).await?.is_empty() {
            return Err(io::Error::new(io::ErrorKind::NotFound, "Suspension participants not found").into());
        }
        let id = EdgeId::new();
        let identifier = TypeqlLiteral::string(&id.to_string())?;
        let now = TypeqlLiteral::datetime(&Timestamp::now().to_string())?;
        self.transaction.execute(&format!(
            "match {matching} insert $suspension ({roles}) isa access-suspension, \
             has graph-id {identifier}, has created-at {now}, has suspended-at {now}, has security-reason {reason};"
        )).await?;
        Ok(id)
    }

    pub async fn restore_access(
        &self, organization: NodeId, collaborator: NodeId, suspension: EdgeId,
    ) -> Result<(), Box<dyn Error>> {
        let org = TypeqlLiteral::string(&organization.to_string())?;
        let person = TypeqlLiteral::string(&collaborator.to_string())?;
        let id = TypeqlLiteral::string(&suspension.to_string())?;
        let now = TypeqlLiteral::datetime(&Timestamp::now().to_string())?;
        let matching = format!(
            "$org isa organization, has graph-id {org}; \
             $person isa collaborator, has graph-id {person}; \
             $suspension (organization: $org, collaborator: $person) isa access-suspension, \
             has graph-id {id}; not {{ $suspension has restored-at $old; }};"
        );
        if self.transaction.documents(&format!(
            "match {matching} fetch {{ \"id\": $suspension.graph-id }};"
        )).await?.is_empty() {
            return Err(io::Error::new(io::ErrorKind::NotFound, "Active suspension not found").into());
        }
        self.transaction.execute(&format!(
            "match {matching} insert $suspension has restored-at {now};"
        )).await
    }

    fn reason(reason: &str) -> Result<TypeqlLiteral, Box<dyn Error>> {
        if reason.trim().is_empty() {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "A decision reason is required").into());
        }
        TypeqlLiteral::string(reason)
    }
}
