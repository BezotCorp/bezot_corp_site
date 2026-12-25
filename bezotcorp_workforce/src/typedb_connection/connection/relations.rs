use std::error::Error;

use crate::typedb_connection::{Connection, TypeqlLiteral};

impl Connection {
    pub(crate) async fn create_task(
        &self,
        id: &str,
        sender_id: &str,
        recipient_id: &str,
        subject: &str,
        content: &str,
        created_at: &str,
    ) -> Result<(), Box<dyn Error>> {
        let query = format!(
            "match $sender isa collaborator, has graph-id {},              $recipient isa collaborator, has graph-id {};              insert $task isa task, has graph-id {}, has created-at {},              has task-status {}, has task-subject {}, has task-content {};              insert $delegation (sender: $sender, recipient: $recipient, task: $task)              isa task-delegation, has graph-id {}, has created-at {};",
            TypeqlLiteral::string(sender_id)?,
            TypeqlLiteral::string(recipient_id)?,
            TypeqlLiteral::string(id)?,
            TypeqlLiteral::datetime(created_at)?,
            TypeqlLiteral::string("pending")?,
            TypeqlLiteral::string(subject)?,
            TypeqlLiteral::string(content)?,
            TypeqlLiteral::string(&format!("{id}:delegation"))?,
            TypeqlLiteral::datetime(created_at)?,
        );

        self.execute_write(&query).await
    }

    pub(crate) async fn bind_task_context(
        &self,
        task_id: &str,
        organization_id: &str,
        contract_id: Option<&str>,
        created_at: &str,
    ) -> Result<(), Box<dyn Error>> {
        self.bind_context(
            "task-context",
            "task",
            task_id,
            organization_id,
            contract_id,
            created_at,
        )
        .await
    }

    pub(crate) async fn bind_session_context(
        &self,
        session_id: &str,
        organization_id: &str,
        contract_id: Option<&str>,
        created_at: &str,
    ) -> Result<(), Box<dyn Error>> {
        self.bind_context(
            "session-context",
            "session",
            session_id,
            organization_id,
            contract_id,
            created_at,
        )
        .await
    }

    async fn bind_context(
        &self,
        relation_type: &str,
        subject_type: &str,
        subject_id: &str,
        organization_id: &str,
        contract_id: Option<&str>,
        created_at: &str,
    ) -> Result<(), Box<dyn Error>> {
        let contract = contract_id
            .map(TypeqlLiteral::string)
            .transpose()?
            .map(|id| format!(", $contract isa contract, has graph-id {id}"))
            .unwrap_or_default();

        let contract_role = contract_id
            .map(|_| ", contract: $contract")
            .unwrap_or_default();

        let query = format!(
            "match $subject isa {subject_type}, has graph-id {},              $organization isa organization, has graph-id {}{contract};              insert $context (             {subject_type}: $subject, organization: $organization{contract_role})              isa {relation_type}, has graph-id {}, has created-at {};",
            TypeqlLiteral::string(subject_id)?,
            TypeqlLiteral::string(organization_id)?,
            TypeqlLiteral::string(&format!("{subject_id}:context"))?,
            TypeqlLiteral::datetime(created_at)?,
        );

        self.execute_write(&query).await
    }

    pub(crate) async fn update_task(
        &self,
        id: &str,
        status: &str,
        report: &str,
        updated_at: &str,
    ) -> Result<(), Box<dyn Error>> {
        let status = match status {
            "pending" | "accepted" | "declined" | "completed" | "cancelled" => status,
            _ => return Err("Invalid task status".into()),
        };

        let query = format!(
            "match $task isa task, has graph-id {},              has task-status $previous;              delete has $previous of $task;              insert $task has task-status {}, has task-report {},              has updated-at {};",
            TypeqlLiteral::string(id)?,
            TypeqlLiteral::string(status)?,
            TypeqlLiteral::string(report)?,
            TypeqlLiteral::date(updated_at)?,
        );

        self.execute_write(&query).await
    }

    pub(crate) async fn create_session(
        &self,
        id: &str,
        collaborator_id: &str,
        model: &str,
        persona: &str,
        created_at: &str,
    ) -> Result<(), Box<dyn Error>> {
        let query = format!(
            "match $collaborator isa collaborator, has graph-id {};              insert $session isa session, has graph-id {}, has created-at {},              has model-name {}, has session-persona {}, has session-status {};              insert $execution (collaborator: $collaborator, session: $session)              isa session-execution, has graph-id {}, has created-at {};",
            TypeqlLiteral::string(collaborator_id)?,
            TypeqlLiteral::string(id)?,
            TypeqlLiteral::datetime(created_at)?,
            TypeqlLiteral::string(model)?,
            TypeqlLiteral::string(persona)?,
            TypeqlLiteral::string("running")?,
            TypeqlLiteral::string(&format!("{id}:execution"))?,
            TypeqlLiteral::datetime(created_at)?,
        );

        self.execute_write(&query).await
    }

    pub(crate) async fn finish_session(
        &self,
        id: &str,
        status: &str,
    ) -> Result<(), Box<dyn Error>> {
        let status = match status {
            "completed" | "failed" => status,
            _ => return Err("Invalid session final status".into()),
        };

        let query = format!(
            "match $session isa session, has graph-id {},              has session-status $previous;              delete has $previous of $session;              insert $session has session-status {};",
            TypeqlLiteral::string(id)?,
            TypeqlLiteral::string(status)?,
        );

        self.execute_write(&query).await
    }

    pub(crate) async fn record_action_result(
        &self,
        id: &str,
        session_id: &str,
        action: &str,
        success: bool,
        output: &str,
        created_at: &str,
    ) -> Result<(), Box<dyn Error>> {
        let query = format!(
            "match $session isa session, has graph-id {};              insert $result isa session-action, has graph-id {}, has created-at {},              has action-name {}, has action-success {}, has action-output {};              insert $relation (session: $session, action: $result)              isa session-action-result, has graph-id {}, has created-at {};",
            TypeqlLiteral::string(session_id)?,
            TypeqlLiteral::string(id)?,
            TypeqlLiteral::datetime(created_at)?,
            TypeqlLiteral::string(action)?,
            success,
            TypeqlLiteral::string(output)?,
            TypeqlLiteral::string(&format!("{id}:relation"))?,
            TypeqlLiteral::datetime(created_at)?,
        );

        self.execute_write(&query).await
    }

    pub(crate) async fn add_responsibility_permissions(
        &self,
        responsibility_id: &str,
        permissions: &[&str],
    ) -> Result<(), Box<dyn Error>> {
        if permissions.is_empty() {
            return Err("A responsibility requires at least one permission".into());
        }

        let mut query = format!(
            "match $responsibility isa responsibility, has graph-id {};              insert $responsibility",
            TypeqlLiteral::string(responsibility_id)?,
        );

        for permission in permissions {
            query.push_str(&format!(
                " has permission-name {}",
                TypeqlLiteral::string(permission)?,
            ));
        }

        query.push(';');
        self.execute_write(&query).await
    }

    pub(crate) async fn assign_position_responsibility(
        &self,
        position_id: &str,
        responsibility_id: &str,
    ) -> Result<(), Box<dyn Error>> {
        let query = format!(
            "match $position isa position, has graph-id {},              $responsibility isa responsibility, has graph-id {};              insert $assignment (position: $position, responsibility: $responsibility)              isa position-responsibility;",
            TypeqlLiteral::string(position_id)?,
            TypeqlLiteral::string(responsibility_id)?,
        );

        self.execute_write(&query).await
    }

    pub(crate) async fn create_contract(
        &self,
        id: &str,
        organization_id: &str,
        collaborator_id: &str,
        starts_at: &str,
        ends_at: Option<&str>,
        terms: &str,
        created_at: &str,
    ) -> Result<(), Box<dyn Error>> {
        let end = ends_at
            .map(TypeqlLiteral::date)
            .transpose()?
            .map(|value| format!(", has ends-at {value}"))
            .unwrap_or_default();

        let query = format!(
            "match $organization isa organization, has graph-id {},              $collaborator isa collaborator, has graph-id {};              insert $contract (organization: $organization, collaborator: $collaborator)              isa contract, has graph-id {}, has created-at {}, has starts-at {},              has contract-terms {}{};",
            TypeqlLiteral::string(organization_id)?,
            TypeqlLiteral::string(collaborator_id)?,
            TypeqlLiteral::string(id)?,
            TypeqlLiteral::datetime(created_at)?,
            TypeqlLiteral::date(starts_at)?,
            TypeqlLiteral::string(terms)?,
            end,
        );

        self.execute_write(&query).await
    }

    pub(crate) async fn record_contract_decision(
        &self,
        id: &str,
        contract_id: &str,
        decision_date: &str,
        sequence: i64,
        status: &str,
        reason: &str,
    ) -> Result<(), Box<dyn Error>> {
        let status = match status {
            "proposed" | "accepted" | "refused" | "suspended" | "terminated" => status,
            _ => return Err("Invalid contract status".into()),
        };

        if sequence < 0 {
            return Err("Decision sequence must be non-negative".into());
        }

        let query = format!(
            "match $contract isa contract, has graph-id {};              insert $decision (contract: $contract) isa contract-decision,              has graph-id {}, has decision-date {}, has decision-sequence {},              has contract-status {}, has decision-reason {};",
            TypeqlLiteral::string(contract_id)?,
            TypeqlLiteral::string(id)?,
            TypeqlLiteral::date(decision_date)?,
            sequence,
            TypeqlLiteral::string(status)?,
            TypeqlLiteral::string(reason)?,
        );

        self.execute_write(&query).await
    }

    pub(crate) async fn assign_contract_target(
        &self,
        id: &str,
        contract_id: &str,
        target_type: &str,
        target_id: &str,
        starts_at: &str,
        ends_at: Option<&str>,
        attributed_at: &str,
    ) -> Result<(), Box<dyn Error>> {
        let target_type = match target_type {
            "position" | "responsibility" => target_type,
            _ => return Err("Contract target must be position or responsibility".into()),
        };

        let end = ends_at
            .map(TypeqlLiteral::date)
            .transpose()?
            .map(|value| format!(", has ends-at {value}"))
            .unwrap_or_default();

        let query = format!(
            "match $contract isa contract, has graph-id {},              $target isa {target_type}, has graph-id {};              insert $assignment (contract: $contract, target: $target)              isa contract-assignment, has graph-id {}, has starts-at {},              has attributed-at {}{};",
            TypeqlLiteral::string(contract_id)?,
            TypeqlLiteral::string(target_id)?,
            TypeqlLiteral::string(id)?,
            TypeqlLiteral::date(starts_at)?,
            TypeqlLiteral::date(attributed_at)?,
            end,
        );

        self.execute_write(&query).await
    }
}
