use std::{error::Error, io};

use bezotcorp_site_common::Timestamp;

use crate::operations::{AdministrativeAct, DecisionOperations};
use crate::{EdgeId, NodeId, Transaction, TypeqlLiteral};

/// Security suspensions. They block the use of permissions without touching
/// what justifies them, and each one is lifted separately.
pub struct SuspensionOperations<'a> {
    transaction: &'a Transaction,
}

impl<'a> SuspensionOperations<'a> {
    pub fn new(transaction: &'a Transaction) -> Self {
        Self { transaction }
    }

    /// Suspends one permission, or every one of them.
    pub async fn suspend(
        &self,
        act: &AdministrativeAct,
        collaborator: NodeId,
        permission: Option<NodeId>,
    ) -> Result<EdgeId, Box<dyn Error>> {
        let id = EdgeId::new();
        let identifier = TypeqlLiteral::edge(id);
        let organization = TypeqlLiteral::node(act.organization());
        let person = TypeqlLiteral::node(collaborator);
        let reason = TypeqlLiteral::string(act.reason())?;
        let now = TypeqlLiteral::datetime(Timestamp::now());

        let (permission_match, permission_role) = match permission {
            Some(permission) => (
                format!(
                    "$permission isa permission, has graph-id {};",
                    TypeqlLiteral::node(permission),
                ),
                ", permission: $permission",
            ),
            None => (String::new(), ""),
        };

        self.transaction
            .write_once(
                &format!(
                    "match $org isa organization, has graph-id {organization}; \
                     $person isa collaborator, has graph-id {person}; {permission_match} \
                     insert $suspension isa access-suspension, \
                     links (organization: $org, collaborator: $person{permission_role}), \
                     has graph-id {identifier}, has created-at {now}, \
                     has suspended-at {now}, has security-reason {reason};"
                ),
                "Suspension participants not found",
            )
            .await?;

        DecisionOperations::new(self.transaction)
            .record(act, "suspend", "access-suspension", &identifier)
            .await?;

        Ok(id)
    }

    /// Lifts one suspension. Permissions come back only if something still
    /// justifies them and no other suspension applies. Nobody lifts their own.
    pub async fn restore(
        &self,
        act: &AdministrativeAct,
        collaborator: NodeId,
        suspension: EdgeId,
    ) -> Result<(), Box<dyn Error>> {
        if act.author() == Some(collaborator) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "A collaborator cannot lift their own suspension",
            )
            .into());
        }

        // Only one of several concurrent restorations can hold this key.
        let key = TypeqlLiteral::string(&format!("restored/{suspension}"))?;
        let identifier = TypeqlLiteral::edge(suspension);
        let organization = TypeqlLiteral::node(act.organization());
        let person = TypeqlLiteral::node(collaborator);
        let now = TypeqlLiteral::datetime(Timestamp::now());

        self.transaction
            .write_once(
                &format!(
                    "match $org isa organization, has graph-id {organization}; \
                     $person isa collaborator, has graph-id {person}; \
                     $suspension isa access-suspension, \
                     links (organization: $org, collaborator: $person), \
                     has graph-id {identifier}; \
                     not {{ $suspension has restored-at $previous; }}; \
                     insert $suspension has exclusive-key {key}, has restored-at {now};"
                ),
                "Active suspension not found",
            )
            .await?;

        DecisionOperations::new(self.transaction)
            .record(act, "restore", "access-suspension", &identifier)
            .await
    }
}
