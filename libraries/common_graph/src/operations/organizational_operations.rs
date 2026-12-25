use std::{error::Error, io};

use serde_json::Value;

use crate::{
    EdgeId, NodeId, OrganizationService, Permission, Position,
    PositionResponsibility, Responsibility, ResponsibilityPermission, Service,
    ServicePosition, Transaction, TypeqlLiteral,
};

pub struct OrganizationalOperations<'a> {
    transaction: &'a Transaction,
}

impl<'a> OrganizationalOperations<'a> {
    pub fn new(transaction: &'a Transaction) -> Self {
        Self { transaction }
    }

    pub async fn create_service(
        &self,
        name: &str,
        kind: &str,
    ) -> Result<NodeId, Box<dyn Error>> {
        let service = Service::new(name, kind)?;

        let id = TypeqlLiteral::string(
            &service.id().to_string(),
        )?;

        let name = TypeqlLiteral::string(service.name())?;
        let kind = TypeqlLiteral::string(service.kind())?;

        let created_at = TypeqlLiteral::datetime(
            &service.created_at().to_string(),
        )?;

        self.transaction.execute(&format!(
            "insert $service isa service, \
             has graph-id {id}, \
             has display-name {name}, \
             has service-kind {kind}, \
             has created-at {created_at};"
        )).await?;

        Ok(service.id())
    }

    pub async fn create_position(
        &self,
        name: &str,
    ) -> Result<NodeId, Box<dyn Error>> {
        let position = Position::new(name)?;

        let id = TypeqlLiteral::string(
            &position.id().to_string(),
        )?;

        let name = TypeqlLiteral::string(position.name())?;

        let created_at = TypeqlLiteral::datetime(
            &position.created_at().to_string(),
        )?;

        self.transaction.execute(&format!(
            "insert $position isa position, \
             has graph-id {id}, \
             has display-name {name}, \
             has created-at {created_at};"
        )).await?;

        Ok(position.id())
    }

    pub async fn create_responsibility(
        &self,
        name: &str,
    ) -> Result<NodeId, Box<dyn Error>> {
        let responsibility = Responsibility::new(name)?;

        let id = TypeqlLiteral::string(
            &responsibility.id().to_string(),
        )?;

        let name = TypeqlLiteral::string(
            responsibility.name(),
        )?;

        let created_at = TypeqlLiteral::datetime(
            &responsibility.created_at().to_string(),
        )?;

        self.transaction.execute(&format!(
            "insert $responsibility isa responsibility, \
             has graph-id {id}, \
             has display-name {name}, \
             has created-at {created_at};"
        )).await?;

        Ok(responsibility.id())
    }

    pub async fn attach_service(
        &self,
        organization_id: NodeId,
        service_id: NodeId,
    ) -> Result<EdgeId, Box<dyn Error>> {
        let relation = OrganizationService::new(
            organization_id,
            service_id,
        );

        let organization = TypeqlLiteral::string(
            &organization_id.to_string(),
        )?;

        let service = TypeqlLiteral::string(
            &service_id.to_string(),
        )?;

        let id = TypeqlLiteral::string(
            &relation.id().to_string(),
        )?;

        let created_at = TypeqlLiteral::datetime(
            &relation.created_at().to_string(),
        )?;

        self.require_node("organization", organization_id).await?;
        self.require_node("service", service_id).await?;

        self.transaction.execute(&format!(
            "match \
             $organization isa organization, has graph-id {organization}; \
             $service isa service, has graph-id {service}; \
             insert $relation \
             (organization: $organization, service: $service) \
             isa organization-service, \
             has graph-id {id}, \
             has created-at {created_at};"
        )).await?;

        Ok(relation.id())
    }

    pub async fn attach_position(
        &self,
        service_id: NodeId,
        position_id: NodeId,
    ) -> Result<EdgeId, Box<dyn Error>> {
        let relation = ServicePosition::new(
            service_id,
            position_id,
        );

        let service = TypeqlLiteral::string(
            &service_id.to_string(),
        )?;

        let position = TypeqlLiteral::string(
            &position_id.to_string(),
        )?;

        let id = TypeqlLiteral::string(
            &relation.id().to_string(),
        )?;

        let created_at = TypeqlLiteral::datetime(
            &relation.created_at().to_string(),
        )?;

        self.require_node("service", service_id).await?;
        self.require_node("position", position_id).await?;

        self.transaction.execute(&format!(
            "match \
             $service isa service, has graph-id {service}; \
             $position isa position, has graph-id {position}; \
             insert $relation \
             (service: $service, position: $position) \
             isa service-position, \
             has graph-id {id}, \
             has created-at {created_at};"
        )).await?;

        Ok(relation.id())
    }

    pub async fn attach_responsibility(
        &self,
        position_id: NodeId,
        responsibility_id: NodeId,
    ) -> Result<EdgeId, Box<dyn Error>> {
        let relation = PositionResponsibility::new(
            position_id,
            responsibility_id,
        );

        let position = TypeqlLiteral::string(
            &position_id.to_string(),
        )?;

        let responsibility = TypeqlLiteral::string(
            &responsibility_id.to_string(),
        )?;

        let id = TypeqlLiteral::string(
            &relation.id().to_string(),
        )?;

        let created_at = TypeqlLiteral::datetime(
            &relation.created_at().to_string(),
        )?;

        self.require_node("position", position_id).await?;
        self.require_node("responsibility", responsibility_id).await?;

        self.transaction.execute(&format!(
            "match \
             $position isa position, has graph-id {position}; \
             $responsibility isa responsibility, \
             has graph-id {responsibility}; \
             insert $relation \
             (position: $position, responsibility: $responsibility) \
             isa position-responsibility, \
             has graph-id {id}, \
             has created-at {created_at};"
        )).await?;

        Ok(relation.id())
    }

    pub async fn services(
        &self,
        organization_id: NodeId,
    ) -> Result<Vec<Value>, Box<dyn Error>> {
        let id = TypeqlLiteral::string(
            &organization_id.to_string(),
        )?;

        self.transaction.documents(&format!(
            "match \
             $organization isa organization, has graph-id {id}; \
             $relation (organization: $organization, service: $service) \
             isa organization-service; \
             fetch {{ \
                 \"id\": $service.graph-id, \
                 \"name\": $service.display-name, \
                 \"kind\": $service.service-kind \
             }};"
        )).await
    }

    pub async fn positions(
        &self,
        service_id: NodeId,
    ) -> Result<Vec<Value>, Box<dyn Error>> {
        let id = TypeqlLiteral::string(
            &service_id.to_string(),
        )?;

        self.transaction.documents(&format!(
            "match \
             $service isa service, has graph-id {id}; \
             $relation (service: $service, position: $position) \
             isa service-position; \
             fetch {{ \
                 \"id\": $position.graph-id, \
                 \"name\": $position.display-name \
             }};"
        )).await
    }

    pub async fn responsibilities(
        &self,
        position_id: NodeId,
    ) -> Result<Vec<Value>, Box<dyn Error>> {
        let id = TypeqlLiteral::string(
            &position_id.to_string(),
        )?;

        self.transaction.documents(&format!(
            "match \
             $position isa position, has graph-id {id}; \
             $relation \
             (position: $position, responsibility: $responsibility) \
             isa position-responsibility; \
             fetch {{ \
                 \"id\": $responsibility.graph-id, \
                 \"name\": $responsibility.display-name \
             }};"
        )).await
    }

    pub async fn responsibility_permissions(
        &self,
        responsibility_id: NodeId,
    ) -> Result<Vec<String>, Box<dyn Error>> {
        self.require_node(
            "responsibility",
            responsibility_id,
        ).await?;

        let id = TypeqlLiteral::string(
            &responsibility_id.to_string(),
        )?;

        let documents = self.transaction.documents(&format!(
            "match \
             $responsibility isa responsibility, \
             has graph-id {id}; \
             $mapping \
             (responsibility: $responsibility, permission: $permission) \
             isa responsibility-permission; \
             fetch {{ \"permission\": $permission.permission-name }};"
        )).await?;

        let mut permissions = Vec::new();

        for document in documents {
            let permission = document.get("permission")
                .and_then(Value::as_str)
                .ok_or_else(|| io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Invalid permission document",
                ))?;

            permissions.push(permission.to_string());
        }

        permissions.sort();
        permissions.dedup();

        Ok(permissions)
    }

    async fn require_node(
        &self,
        kind: &str,
        id: NodeId,
    ) -> Result<(), Box<dyn Error>> {
        let identifier = TypeqlLiteral::string(
            &id.to_string(),
        )?;

        let documents = self.transaction.documents(&format!(
            "match $node isa {kind}, has graph-id {identifier}; \
             fetch {{ \"id\": $node.graph-id }};"
        )).await?;

        match documents.len() {
            1 => Ok(()),
            0 => Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("Unknown {kind}: {id}"),
            ).into()),
            _ => Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Duplicate {kind}: {id}"),
            ).into()),
        }
    }

    pub async fn create_permission(&self, name: &str) -> Result<NodeId, Box<dyn Error>> {
        let permission = Permission::new(name)?;
        let name = TypeqlLiteral::string(permission.name())?;
        let id = TypeqlLiteral::string(&permission.id().to_string())?;
        let created = TypeqlLiteral::datetime(&permission.created_at().to_string())?;
        self.transaction.execute(&format!(
            "insert $permission isa permission, has graph-id {id}, \
             has permission-name {name}, has created-at {created};"
        )).await?;
        Ok(permission.id())
    }

    pub async fn attach_permission(
        &self, responsibility: NodeId, permission: NodeId,
    ) -> Result<EdgeId, Box<dyn Error>> {
        self.require_node("responsibility", responsibility).await?;
        self.require_node("permission", permission).await?;
        let relation = ResponsibilityPermission::new(responsibility, permission);
        let responsibility = TypeqlLiteral::string(&responsibility.to_string())?;
        let permission = TypeqlLiteral::string(&permission.to_string())?;
        let id = TypeqlLiteral::string(&relation.id().to_string())?;
        let created = TypeqlLiteral::datetime(&relation.created_at().to_string())?;
        self.transaction.execute(&format!(
            "match $responsibility isa responsibility, has graph-id {responsibility}; \
             $permission isa permission, has graph-id {permission}; \
             insert $mapping (responsibility: $responsibility, permission: $permission) \
             isa responsibility-permission, has graph-id {id}, has created-at {created};"
        )).await?;
        Ok(relation.id())
    }
}
