use std::{error::Error, io};

use bezotcorp_site_common::{CalendarDate, Timestamp, today_yyyy_mm_dd};
use serde_json::{Value, json};

use crate::operations::{
    AdministrativeAct, AssignmentKind, AuthorizationOperations, DecisionOperations,
    HierarchyOperations, StructuralRevocation, require_no_retroactive_date,
};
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

    pub async fn detach_service_no_retroactive_date(
        &self,
        act: &AdministrativeAct,
        service: NodeId,
        date: &CalendarDate,
    ) -> Result<(), Box<dyn Error>> {
        require_no_retroactive_date(date)?;
        self.detach_service(act, service, date).await
    }

    /// Allows an effective date before the recording date.
    pub async fn detach_service_with_retroactive_date(
        &self,
        act: &AdministrativeAct,
        service: NodeId,
        date: &CalendarDate,
    ) -> Result<(), Box<dyn Error>> {
        self.detach_service(act, service, date).await
    }

    async fn detach_service(
        &self,
        act: &AdministrativeAct,
        service: NodeId,
        date: &CalendarDate,
    ) -> Result<(), Box<dyn Error>> {
        self.require_owned(act.organization(), "service", service)
            .await?;

        self.detach(
            act,
            "organization-service",
            ("organization", act.organization()),
            ("service", service),
            date,
        )
        .await
    }

    pub async fn detach_position_no_retroactive_date(
        &self,
        act: &AdministrativeAct,
        service: NodeId,
        position: NodeId,
        date: &CalendarDate,
    ) -> Result<(), Box<dyn Error>> {
        require_no_retroactive_date(date)?;
        self.detach_position(act, service, position, date).await
    }

    /// Allows an effective date before the recording date.
    pub async fn detach_position_with_retroactive_date(
        &self,
        act: &AdministrativeAct,
        service: NodeId,
        position: NodeId,
        date: &CalendarDate,
    ) -> Result<(), Box<dyn Error>> {
        self.detach_position(act, service, position, date).await
    }

    async fn detach_position(
        &self,
        act: &AdministrativeAct,
        service: NodeId,
        position: NodeId,
        date: &CalendarDate,
    ) -> Result<(), Box<dyn Error>> {
        self.require_owned(act.organization(), "service", service)
            .await?;

        self.require_owned(act.organization(), "position", position)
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

    pub async fn detach_responsibility_no_retroactive_date(
        &self,
        act: &AdministrativeAct,
        position: NodeId,
        responsibility: NodeId,
        date: &CalendarDate,
    ) -> Result<(), Box<dyn Error>> {
        require_no_retroactive_date(date)?;
        self.detach_responsibility(act, position, responsibility, date)
            .await
    }

    /// Allows an effective date before the recording date.
    pub async fn detach_responsibility_with_retroactive_date(
        &self,
        act: &AdministrativeAct,
        position: NodeId,
        responsibility: NodeId,
        date: &CalendarDate,
    ) -> Result<(), Box<dyn Error>> {
        self.detach_responsibility(act, position, responsibility, date)
            .await
    }

    async fn detach_responsibility(
        &self,
        act: &AdministrativeAct,
        position: NodeId,
        responsibility: NodeId,
        date: &CalendarDate,
    ) -> Result<(), Box<dyn Error>> {
        self.require_owned(act.organization(), "position", position)
            .await?;

        self.require_owned(act.organization(), "responsibility", responsibility)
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

    pub async fn detach_permission_no_retroactive_date(
        &self,
        act: &AdministrativeAct,
        responsibility: NodeId,
        permission: NodeId,
        date: &CalendarDate,
    ) -> Result<(), Box<dyn Error>> {
        require_no_retroactive_date(date)?;
        self.detach_permission(act, responsibility, permission, date)
            .await
    }

    /// Allows an effective date before the recording date.
    pub async fn detach_permission_with_retroactive_date(
        &self,
        act: &AdministrativeAct,
        responsibility: NodeId,
        permission: NodeId,
        date: &CalendarDate,
    ) -> Result<(), Box<dyn Error>> {
        self.detach_permission(act, responsibility, permission, date)
            .await
    }

    async fn detach_permission(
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
        date: &CalendarDate,
    ) -> Result<(), Box<dyn Error>> {
        match kind {
            AssignmentKind::Position => {
                self.require_owned(organization, "position", target).await?;
                let attached = self
                    .transaction
                    .documents(&format!(
                        "match $org isa organization, has graph-id {}; \
                     $position isa position, has graph-id {}; {} \
                     fetch {{ \"id\": $position.graph-id }};",
                        TypeqlLiteral::node(organization),
                        TypeqlLiteral::node(target),
                        AuthorizationOperations::position_membership(date),
                    ))
                    .await?;
                if attached.is_empty() {
                    return Err(Self::missing(
                        "Position is not attached on the effective date",
                    ));
                }
                Ok(())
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

    /// All services ever attached to the organization, including detached ones.
    pub async fn historical_services(
        &self,
        organization: NodeId,
    ) -> Result<Vec<Value>, Box<dyn Error>> {
        self.children_with_history(
            "organization-service",
            ("organization", organization),
            "service",
            "\"name\": $child.display-name, \"kind\": $child.service-kind",
            true,
        )
        .await
    }

    /// All positions ever attached to this service.
    pub async fn historical_positions(
        &self,
        service: NodeId,
    ) -> Result<Vec<Value>, Box<dyn Error>> {
        self.children_with_history(
            "service-position",
            ("service", service),
            "position",
            "\"name\": $child.display-name",
            true,
        )
        .await
    }

    /// Ownership is independent of whether a responsibility is currently attached.
    pub async fn owned_responsibilities(
        &self,
        organization: NodeId,
    ) -> Result<Vec<Value>, Box<dyn Error>> {
        let documents = self.transaction.documents(&format!(
            "match $organization isa organization, has graph-id {}; \
             $decision isa administrative-decision, links (organization: $organization, subject: $responsibility), \
             has decision-kind \"create\"; $responsibility isa responsibility; \
             fetch {{ \"id\": $responsibility.graph-id, \"name\": $responsibility.display-name }};",
            TypeqlLiteral::node(organization),
        )).await?;
        Ok(documents
            .into_iter()
            .map(GraphDocument::into_value)
            .collect())
    }

    /// Name of a position of the organization.
    pub async fn position_name(
        &self,
        organization: NodeId,
        position: NodeId,
    ) -> Result<String, Box<dyn Error>> {
        self.transaction
            .documents(&format!(
                "match $org isa organization, has graph-id {}; \
                 $position isa position, has graph-id {}; \
                 {} \
                 fetch {{ \"name\": $position.display-name }};",
                TypeqlLiteral::node(organization),
                TypeqlLiteral::node(position),
                AuthorizationOperations::position_membership(&CalendarDate::parse(
                    &today_yyyy_mm_dd()
                )?),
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
        let mut active_services = std::collections::BTreeSet::new();
        let mut active_positions = std::collections::BTreeSet::new();
        let mut active_responsibilities = std::collections::BTreeSet::new();

        for service in &mut services {
            let service_id = Self::id(service)?;
            active_services.insert(service_id);
            let mut positions = self.positions(service_id).await?;

            for position in &mut positions {
                let position_id = Self::id(position)?;
                active_positions.insert(position_id);
                let responsibilities = self.responsibilities(position_id).await?;
                for responsibility in &responsibilities {
                    active_responsibilities.insert(Self::id(responsibility)?);
                }
                position["responsibilities"] = self.with_permissions(responsibilities).await?;
            }

            service["positions"] = json!(positions);
        }

        let mut detached_services = Vec::new();
        let mut detached_positions = std::collections::BTreeMap::new();
        for service in self.historical_services(organization).await? {
            let service_id = Self::id(&service)?;
            if !active_services.contains(&service_id) {
                detached_services.push(service);
            }
            for position in self.historical_positions(service_id).await? {
                let position_id = Self::id(&position)?;
                if !active_positions.contains(&position_id) {
                    detached_positions.entry(position_id).or_insert(position);
                }
            }
        }

        let mut unattached = Vec::new();
        for responsibility in self.owned_responsibilities(organization).await? {
            if !active_responsibilities.contains(&Self::id(&responsibility)?) {
                unattached.push(responsibility);
            }
        }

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
            "reporting": HierarchyOperations::new(self.transaction)
                .effective(organization, &CalendarDate::parse(&today_yyyy_mm_dd())?).await?,
            "detached_services": detached_services,
            "detached_positions": detached_positions.into_values().collect::<Vec<_>>(),
            "unattached_responsibilities": self.with_permissions(unattached).await?,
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
        self.children_with_history(
            relation,
            (parent_role, parent),
            child_role,
            projection,
            false,
        )
        .await
    }

    async fn children_with_history(
        &self,
        relation: &str,
        (parent_role, parent): (&str, NodeId),
        child_role: &str,
        projection: &str,
        include_detached: bool,
    ) -> Result<Vec<Value>, Box<dyn Error>> {
        let parent = TypeqlLiteral::node(parent);
        let active = if include_detached {
            String::new()
        } else {
            let day = TypeqlLiteral::date(&CalendarDate::parse(&today_yyyy_mm_dd())?).to_string();
            AuthorizationOperations::structural_link("relation", &day)
        };

        let documents = self
            .transaction
            .documents(&format!(
                "match $parent isa {parent_role}, has graph-id {parent}; \
                 $relation isa {relation}, links ({parent_role}: $parent, {child_role}: $child), \
                 has created-at $created; \
                 {active} \
                 sort $created; \
                 fetch {{ \"id\": $child.graph-id, {projection} }};"
            ))
            .await?;

        let mut ids = std::collections::BTreeSet::new();
        let mut children = Vec::new();
        for document in documents {
            if ids.insert(document.node_id("id")?) {
                children.push(document.into_value());
            }
        }
        Ok(children)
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
        let day = TypeqlLiteral::date(&CalendarDate::parse(&today_yyyy_mm_dd())?).to_string();

        // A scheduled detachment releases the exclusive key immediately, but
        // the old association remains effective until its revocation date.
        let overlapping = self
            .transaction
            .documents(&format!(
                "match $parent isa {parent_role}, has graph-id {parent}; \
             $child isa {child_role}, has graph-id {child}; \
             $relation isa {relation}, links ({parent_role}: $parent, {child_role}: $child); {} \
             fetch {{ \"id\": $relation.graph-id }};",
                AuthorizationOperations::structural_link("relation", &day),
            ))
            .await?;
        if !overlapping.is_empty() {
            return Err(Self::duplicate("This association is still effective"));
        }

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
        (parent_role, parent): (&str, NodeId),
        (child_role, child): (&str, NodeId),
        date: &CalendarDate,
    ) -> Result<(), Box<dyn Error>> {
        let parent = TypeqlLiteral::node(parent);
        let child = TypeqlLiteral::node(child);
        let day = TypeqlLiteral::date(date).to_string();
        let scope = format!(
            "$parent isa {parent_role}, has graph-id {parent}; \
             $child isa {child_role}, has graph-id {child}; \
             $record links ({parent_role}: $parent, {child_role}: $child);"
        );
        // A scheduled revocation has already released its exclusive key.
        // Select the relationship effective on the requested date instead of that key.
        let current = self
            .transaction
            .documents(&format!(
                "match $record isa {relation}; {scope} {} fetch {{ \"id\": $record.graph-id }};",
                AuthorizationOperations::structural_link("record", &day),
            ))
            .await?;
        let current = match current.as_slice() {
            [] => return Err(Self::missing("Unknown effective association")),
            [current] => current,
            _ => {
                return Err(bezotcorp_site_common::invalid_data(
                    "Duplicate effective structural association",
                )
                .into());
            }
        };

        StructuralRevocation::apply(
            self.transaction,
            act,
            relation,
            current.edge_id("id")?,
            &scope,
            date,
        )
        .await
    }

    pub(crate) async fn require_owned(
        &self,
        organization: NodeId,
        kind: &str,
        id: NodeId,
    ) -> Result<(), Box<dyn Error>> {
        let owners = self.organizations_using(kind, id).await?;
        if owners.iter().any(|owner| *owner != organization) && owners.contains(&organization) {
            return Err(bezotcorp_site_common::invalid_data(
                "Conflicting organizational ownership",
            )
            .into());
        }
        if owners.contains(&organization) {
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
        self.require_owned(organization, kind, id).await
    }

    async fn organizations_using(
        &self,
        kind: &str,
        id: NodeId,
    ) -> Result<Vec<NodeId>, Box<dyn Error>> {
        // Creation is the permanent ownership boundary, independent of
        // attachment, assignment, or revocation of organizational links.
        let pattern = "$decision isa administrative-decision, \
             links (organization: $organization, subject: $owned), \
             has decision-kind \"create\";";

        self.transaction
            .documents(&format!(
                "match $owned isa {kind}, has graph-id {}; \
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
