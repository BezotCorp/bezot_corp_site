use std::{error::Error, io};

use bezotcorp_site_common::{CalendarDate, Timestamp};
use serde_json::{Value, json};

use crate::operations::{AdministrativeAct, AssignmentKind, DecisionOperations};
use crate::{
    EdgeId, GraphDocument, NodeId, OrganizationService, Permission, Position,
    PositionResponsibility, Responsibility, ResponsibilityPermission, Service, ServicePosition,
    Transaction, TypeqlLiteral,
};

/// Internal structure of an organization: services, positions,
/// responsibilities and the permissions they require.
///
/// An administrator only acts on their own organization. Services, positions
/// and responsibilities used by another organization are out of reach, since
/// changing them would change the permissions granted there.
pub struct OrganizationalOperations<'a> {
    transaction: &'a Transaction,
}

impl<'a> OrganizationalOperations<'a> {
    pub fn new(transaction: &'a Transaction) -> Self {
        Self { transaction }
    }

    /// Creates a service attached to the organization.
    pub async fn create_service(
        &self,
        act: &AdministrativeAct,
        name: &str,
        kind: &str,
    ) -> Result<NodeId, Box<dyn Error>> {
        let service = Service::new(name, kind)?;

        self.insert_node(
            act,
            "service",
            service.id(),
            service.created_at(),
            &format!(
                "has display-name {}, has service-kind {}",
                TypeqlLiteral::string(service.name())?,
                TypeqlLiteral::string(service.kind())?,
            ),
        )
        .await?;

        self.attach_service(act, service.id()).await?;

        Ok(service.id())
    }

    /// Creates a position attached to a service of the organization.
    pub async fn create_position(
        &self,
        act: &AdministrativeAct,
        service: NodeId,
        name: &str,
    ) -> Result<NodeId, Box<dyn Error>> {
        let position = Position::new(name)?;

        self.insert_node(
            act,
            "position",
            position.id(),
            position.created_at(),
            &format!(
                "has display-name {}",
                TypeqlLiteral::string(position.name())?,
            ),
        )
        .await?;

        self.attach_position(act, service, position.id()).await?;

        Ok(position.id())
    }

    pub async fn create_responsibility(
        &self,
        act: &AdministrativeAct,
        name: &str,
    ) -> Result<NodeId, Box<dyn Error>> {
        let responsibility = Responsibility::new(name)?;

        self.insert_node(
            act,
            "responsibility",
            responsibility.id(),
            responsibility.created_at(),
            &format!(
                "has display-name {}",
                TypeqlLiteral::string(responsibility.name())?,
            ),
        )
        .await?;

        Ok(responsibility.id())
    }

    /// Permissions name technical capabilities: they are shared by every
    /// organization and identified by their name.
    pub async fn create_permission(
        &self,
        act: &AdministrativeAct,
        name: &str,
    ) -> Result<NodeId, Box<dyn Error>> {
        let permission = Permission::new(name)?;

        if self.permission(name).await?.is_some() {
            return Err(Self::duplicate("This permission already exists"));
        }

        self.insert_node(
            act,
            "permission",
            permission.id(),
            permission.created_at(),
            &format!(
                "has permission-name {}",
                TypeqlLiteral::string(permission.name())?,
            ),
        )
        .await?;

        Ok(permission.id())
    }

    pub async fn permission(&self, name: &str) -> Result<Option<NodeId>, Box<dyn Error>> {
        let name = TypeqlLiteral::string(name)?;

        self.transaction
            .documents(&format!(
                "match $permission isa permission, has permission-name {name}; \
                 fetch {{ \"id\": $permission.graph-id }};"
            ))
            .await?
            .first()
            .map(|document| document.node_id("id").map_err(Into::into))
            .transpose()
    }

    pub async fn attach_service(
        &self,
        act: &AdministrativeAct,
        service: NodeId,
    ) -> Result<EdgeId, Box<dyn Error>> {
        let relation = OrganizationService::new(act.organization(), service);

        self.require_not_foreign(act.organization(), "service", service)
            .await?;

        self.attach(
            act,
            "organization-service",
            ("organization", relation.organization_id()),
            ("service", relation.service_id()),
            relation.id(),
            relation.created_at(),
        )
        .await
    }

    pub async fn attach_position(
        &self,
        act: &AdministrativeAct,
        service: NodeId,
        position: NodeId,
    ) -> Result<EdgeId, Box<dyn Error>> {
        let relation = ServicePosition::new(service, position);

        self.require_owned(act.organization(), "service", service)
            .await?;
        self.require_not_foreign(act.organization(), "position", position)
            .await?;

        self.attach(
            act,
            "service-position",
            ("service", relation.service_id()),
            ("position", relation.position_id()),
            relation.id(),
            relation.created_at(),
        )
        .await
    }

    pub async fn attach_responsibility(
        &self,
        act: &AdministrativeAct,
        position: NodeId,
        responsibility: NodeId,
    ) -> Result<EdgeId, Box<dyn Error>> {
        let relation = PositionResponsibility::new(position, responsibility);

        self.require_owned(act.organization(), "position", position)
            .await?;
        self.require_not_foreign(act.organization(), "responsibility", responsibility)
            .await?;

        self.attach(
            act,
            "position-responsibility",
            ("position", relation.position_id()),
            ("responsibility", relation.responsibility_id()),
            relation.id(),
            relation.created_at(),
        )
        .await
    }

    pub async fn attach_permission(
        &self,
        act: &AdministrativeAct,
        responsibility: NodeId,
        permission: NodeId,
    ) -> Result<EdgeId, Box<dyn Error>> {
        let relation = ResponsibilityPermission::new(responsibility, permission);

        self.require_not_foreign(act.organization(), "responsibility", responsibility)
            .await?;

        self.attach(
            act,
            "responsibility-permission",
            ("responsibility", relation.responsibility_id()),
            ("permission", relation.permission_id()),
            relation.id(),
            relation.created_at(),
        )
        .await
    }

    pub async fn detach_service(
        &self,
        act: &AdministrativeAct,
        service: NodeId,
        date: &CalendarDate,
    ) -> Result<(), Box<dyn Error>> {
        self.detach(
            act,
            "organization-service",
            ("organization", act.organization()),
            ("service", service),
            date,
        )
        .await
    }

    pub async fn detach_position(
        &self,
        act: &AdministrativeAct,
        service: NodeId,
        position: NodeId,
        date: &CalendarDate,
    ) -> Result<(), Box<dyn Error>> {
        self.require_owned(act.organization(), "service", service)
            .await?;

        self.detach(
            act,
            "service-position",
            ("service", service),
            ("position", position),
            date,
        )
        .await
    }

    pub async fn detach_responsibility(
        &self,
        act: &AdministrativeAct,
        position: NodeId,
        responsibility: NodeId,
        date: &CalendarDate,
    ) -> Result<(), Box<dyn Error>> {
        self.require_owned(act.organization(), "position", position)
            .await?;

        self.detach(
            act,
            "position-responsibility",
            ("position", position),
            ("responsibility", responsibility),
            date,
        )
        .await
    }

    pub async fn detach_permission(
        &self,
        act: &AdministrativeAct,
        responsibility: NodeId,
        permission: NodeId,
        date: &CalendarDate,
    ) -> Result<(), Box<dyn Error>> {
        self.require_not_foreign(act.organization(), "responsibility", responsibility)
            .await?;

        self.detach(
            act,
            "responsibility-permission",
            ("responsibility", responsibility),
            ("permission", permission),
            date,
        )
        .await
    }

    /// Checks that something can be given to a collaborator of the
    /// organization.
    pub(crate) async fn require_assignable(
        &self,
        organization: NodeId,
        kind: AssignmentKind,
        target: NodeId,
    ) -> Result<(), Box<dyn Error>> {
        match kind {
            AssignmentKind::Position => {
                self.require_owned(organization, "position", target).await
            }
            AssignmentKind::Responsibility => {
                self.require_not_foreign(organization, "responsibility", target)
                    .await
            }
            AssignmentKind::Permission => Ok(()),
        }
    }

    pub async fn services(&self, organization: NodeId) -> Result<Vec<Value>, Box<dyn Error>> {
        self.children(
            "organization-service",
            ("organization", organization),
            "service",
            "\"name\": $child.display-name, \"kind\": $child.service-kind",
        )
        .await
    }

    pub async fn positions(&self, service: NodeId) -> Result<Vec<Value>, Box<dyn Error>> {
        self.children(
            "service-position",
            ("service", service),
            "position",
            "\"name\": $child.display-name",
        )
        .await
    }

    /// Name of a position of the organization.
    pub async fn position_name(
        &self,
        organization: NodeId,
        position: NodeId,
    ) -> Result<String, Box<dyn Error>> {
        self.transaction
            .documents(&format!(
                "match $organization isa organization, has graph-id {}; \
                 $position isa position, has graph-id {}; \
                 $in-organization isa organization-service, \
                 links (organization: $organization, service: $service); \
                 not {{ $in-organization has revoked-at $r1; }}; \
                 $in-service isa service-position, \
                 links (service: $service, position: $position); \
                 not {{ $in-service has revoked-at $r2; }}; \
                 fetch {{ \"name\": $position.display-name }};",
                TypeqlLiteral::node(organization),
                TypeqlLiteral::node(position),
            ))
            .await?
            .first()
            .ok_or_else(|| {
                Self::missing(&format!(
                    "Unknown position in this organization: {position}",
                ))
            })?
            .text("name")
            .map(str::to_string)
            .map_err(Into::into)
    }

    pub async fn responsibilities(&self, position: NodeId) -> Result<Vec<Value>, Box<dyn Error>> {
        self.children(
            "position-responsibility",
            ("position", position),
            "responsibility",
            "\"name\": $child.display-name",
        )
        .await
    }

    pub async fn responsibility_permissions(
        &self,
        responsibility: NodeId,
    ) -> Result<Vec<Value>, Box<dyn Error>> {
        self.children(
            "responsibility-permission",
            ("responsibility", responsibility),
            "permission",
            "\"name\": $child.permission-name",
        )
        .await
    }

    /// The whole current structure of an organization, the responsibilities
    /// it created without attaching them to a position, and the permissions
    /// that exist.
    pub async fn catalog(&self, organization: NodeId) -> Result<Value, Box<dyn Error>> {
        let mut services = self.services(organization).await?;

        for service in &mut services {
            let mut positions = self.positions(Self::id(service)?).await?;

            for position in &mut positions {
                let responsibilities = self.responsibilities(Self::id(position)?).await?;
                position["responsibilities"] = self.with_permissions(responsibilities).await?;
            }

            service["positions"] = json!(positions);
        }

        let created = self
            .transaction
            .documents(&format!(
                "match $organization isa organization, has graph-id {}; \
                 $decision isa administrative-decision, \
                 links (organization: $organization, subject: $responsibility), \
                 has decision-kind \"create\"; \
                 $responsibility isa responsibility; \
                 not {{ $attached isa position-responsibility, \
                 links (responsibility: $responsibility); \
                 not {{ $attached has revoked-at $detachment; }}; }}; \
                 fetch {{ \"id\": $responsibility.graph-id, \
                 \"name\": $responsibility.display-name }};",
                TypeqlLiteral::node(organization),
            ))
            .await?
            .into_iter()
            .map(GraphDocument::into_value)
            .collect::<Vec<_>>();

        let permissions = self
            .transaction
            .documents(
                "match $permission isa permission, has permission-name $name; \
                 sort $name; \
                 fetch { \"id\": $permission.graph-id, \"name\": $name };",
            )
            .await?
            .into_iter()
            .map(GraphDocument::into_value)
            .collect::<Vec<_>>();

        Ok(json!({
            "services": services,
            "unattached_responsibilities": self.with_permissions(created).await?,
            "permissions": permissions,
        }))
    }

    async fn with_permissions(
        &self,
        mut responsibilities: Vec<Value>,
    ) -> Result<Value, Box<dyn Error>> {
        for responsibility in &mut responsibilities {
            responsibility["permissions"] = json!(
                self.responsibility_permissions(Self::id(responsibility)?)
                    .await?
            );
        }

        Ok(json!(responsibilities))
    }

    async fn children(
        &self,
        relation: &str,
        (parent_role, parent): (&str, NodeId),
        child_role: &str,
        projection: &str,
    ) -> Result<Vec<Value>, Box<dyn Error>> {
        let parent = TypeqlLiteral::node(parent);

        let documents = self
            .transaction
            .documents(&format!(
                "match $parent isa {parent_role}, has graph-id {parent}; \
                 $relation isa {relation}, links ({parent_role}: $parent, {child_role}: $child), \
                 has created-at $created; \
                 not {{ $relation has revoked-at $revocation; }}; \
                 sort $created; \
                 fetch {{ \"id\": $child.graph-id, {projection} }};"
            ))
            .await?;

        Ok(documents
            .into_iter()
            .map(GraphDocument::into_value)
            .collect())
    }

    async fn insert_node(
        &self,
        act: &AdministrativeAct,
        kind: &str,
        id: NodeId,
        created_at: Timestamp,
        attributes: &str,
    ) -> Result<(), Box<dyn Error>> {
        let id = TypeqlLiteral::node(id);
        let created = TypeqlLiteral::datetime(created_at);

        self.transaction
            .write(&format!(
                "insert $node isa {kind}, has graph-id {id}, \
                 has created-at {created}, {attributes};"
            ))
            .await?;

        DecisionOperations::new(self.transaction)
            .record(act, "create", kind, &id)
            .await
    }

    async fn attach(
        &self,
        act: &AdministrativeAct,
        relation: &str,
        (parent_role, parent): (&str, NodeId),
        (child_role, child): (&str, NodeId),
        id: EdgeId,
        created_at: Timestamp,
    ) -> Result<EdgeId, Box<dyn Error>> {
        let key = Self::association_key(relation, parent, child)?;

        let repeated = self
            .transaction
            .documents(&format!(
                "match $relation isa {relation}, has exclusive-key {key}; \
                 fetch {{ \"id\": $relation.graph-id }};"
            ))
            .await?;

        if !repeated.is_empty() {
            return Err(Self::duplicate("This association already exists"));
        }

        let identifier = TypeqlLiteral::edge(id);
        let created = TypeqlLiteral::datetime(created_at);
        let parent = TypeqlLiteral::node(parent);
        let child = TypeqlLiteral::node(child);

        self.transaction
            .write_once(
                &format!(
                    "match $parent isa {parent_role}, has graph-id {parent}; \
                     $child isa {child_role}, has graph-id {child}; \
                     insert $relation isa {relation}, \
                     links ({parent_role}: $parent, {child_role}: $child), \
                     has graph-id {identifier}, has exclusive-key {key}, \
                     has created-at {created};"
                ),
                &format!("Unknown {parent_role} or {child_role}"),
            )
            .await?;

        DecisionOperations::new(self.transaction)
            .record(act, "attach", relation, &identifier)
            .await?;

        Ok(id)
    }

    async fn detach(
        &self,
        act: &AdministrativeAct,
        relation: &str,
        (_, parent): (&str, NodeId),
        (_, child): (&str, NodeId),
        date: &CalendarDate,
    ) -> Result<(), Box<dyn Error>> {
        let key = Self::association_key(relation, parent, child)?;

        let current = self
            .transaction
            .documents(&format!(
                "match $relation isa {relation}, has exclusive-key {key}; \
                 fetch {{ \"id\": $relation.graph-id }};"
            ))
            .await?;

        let Some(current) = current.first() else {
            return Err(Self::missing("Unknown association"));
        };

        // Only one of several concurrent detachments can hold this key.
        let id = current.edge_id("id")?;
        let closing = TypeqlLiteral::string(&format!("closed/{id}"))?;
        let id = TypeqlLiteral::edge(id);
        let date = TypeqlLiteral::date(date);
        let reason = TypeqlLiteral::string(act.reason())?;

        self.transaction
            .write_once(
                &format!(
                    "match $relation isa {relation}, has graph-id {id}, has exclusive-key $key; \
                     delete has $key of $relation; \
                     insert $relation has exclusive-key {closing}, \
                     has revoked-at {date}, has revocation-reason {reason};"
                ),
                "Unknown association",
            )
            .await?;

        DecisionOperations::new(self.transaction)
            .record(act, "detach", relation, &id)
            .await
    }

    async fn require_owned(
        &self,
        organization: NodeId,
        kind: &str,
        id: NodeId,
    ) -> Result<(), Box<dyn Error>> {
        if self.organizations_using(kind, id).await?.contains(&organization) {
            return Ok(());
        }

        Err(Self::missing(&format!(
            "Unknown {kind} in this organization: {id}",
        )))
    }

    async fn require_not_foreign(
        &self,
        organization: NodeId,
        kind: &str,
        id: NodeId,
    ) -> Result<(), Box<dyn Error>> {
        if self
            .organizations_using(kind, id)
            .await?
            .iter()
            .all(|user| *user == organization)
        {
            return Ok(());
        }

        Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("This {kind} belongs to another organization: {id}"),
        )
        .into())
    }

    async fn organizations_using(
        &self,
        kind: &str,
        id: NodeId,
    ) -> Result<Vec<NodeId>, Box<dyn Error>> {
        let in_organization = "$in-organization isa organization-service, \
             links (organization: $organization, service: $service); \
             not { $in-organization has revoked-at $r1; };";
        let in_service = "$in-service isa service-position, \
             links (service: $service, position: $position); \
             not { $in-service has revoked-at $r2; };";
        let in_position = "$in-position isa position-responsibility, \
             links (position: $position, responsibility: $responsibility); \
             not { $in-position has revoked-at $r3; };";

        let pattern = match kind {
            "service" => in_organization.to_string(),
            "position" => format!("{in_organization} {in_service}"),
            _ => format!(
                "{{ {in_organization} {in_service} {in_position} }} or \
                 {{ $assignment isa responsibility-assignment, \
                 links (organization: $organization, responsibility: $responsibility); \
                 not {{ $assignment has revoked-at $r4; }}; }};"
            ),
        };

        self.transaction
            .documents(&format!(
                "match ${kind} isa {kind}, has graph-id {}; \
                 $organization isa organization; {pattern} \
                 fetch {{ \"id\": $organization.graph-id }};",
                TypeqlLiteral::node(id),
            ))
            .await?
            .iter()
            .map(|document| document.node_id("id").map_err(Into::into))
            .collect()
    }

    fn association_key(
        relation: &str,
        parent: NodeId,
        child: NodeId,
    ) -> Result<TypeqlLiteral, Box<dyn Error>> {
        TypeqlLiteral::string(&format!("{relation}/{parent}/{child}"))
    }

    fn id(value: &Value) -> io::Result<NodeId> {
        NodeId::parse(value["id"].as_str().unwrap_or_default())
    }

    fn missing(message: &str) -> Box<dyn Error> {
        io::Error::new(io::ErrorKind::NotFound, message).into()
    }

    fn duplicate(message: &str) -> Box<dyn Error> {
        io::Error::new(io::ErrorKind::AlreadyExists, message).into()
    }
}
