use std::{env, error::Error};

use futures_util::TryStreamExt;

use typedb_driver::{
    Addresses, Credentials, DriverOptions, DriverTlsConfig, TransactionType, TypeDBDriver,
};

pub(crate) struct TypeDbConnection {
    driver: TypeDBDriver,
    database: String,
}

impl TypeDbConnection {
    pub(crate) async fn from_environment() -> Result<Self, Box<dyn Error>> {
        let address = env::var("WORKFORCE_TYPEDB_ADDRESS")?;
        let database = env::var("WORKFORCE_TYPEDB_DATABASE")?;
        let username = env::var("WORKFORCE_TYPEDB_USERNAME")?;
        let password = env::var("WORKFORCE_TYPEDB_PASSWORD")?;
        let tls = match env::var("WORKFORCE_TYPEDB_TLS")?.as_str() {
            "true" => DriverTlsConfig::enabled_with_native_root_ca(),
            "false" => DriverTlsConfig::disabled(),
            _ => return Err("WORKFORCE_TYPEDB_TLS must be true or false".into()),
        };

        let driver = TypeDBDriver::new(
            Addresses::try_from_address_str(&address)?,
            Credentials::new(&username, &password),
            DriverOptions::new(tls),
        )
        .await?;

        Ok(Self { driver, database })
    }

    fn string_literal(value: &str) -> Result<String, Box<dyn Error>> {
        if value.chars().any(char::is_control) {
            return Err("Control characters are not supported".into());
        }

        let escaped = value.replace('\\', "\\\\").replace('"', "\\\"");
        Ok(format!("\"{escaped}\""))
    }

    fn date_literal(value: &str) -> Result<&str, Box<dyn Error>> {
        if value.len() != 10
            || !value.chars().enumerate().all(|(index, character)| {
                if matches!(index, 4 | 7) {
                    character == '-'
                } else {
                    character.is_ascii_digit()
                }
            })
        {
            return Err("Invalid date literal".into());
        }

        Ok(value)
    }

    fn datetime_literal(value: &str) -> Result<&str, Box<dyn Error>> {
        if value.is_empty()
            || !value.chars().all(|character| {
                character.is_ascii_digit()
                    || matches!(character, '-' | '+' | ':' | '.' | 'T' | 'Z')
            })
        {
            return Err("Invalid datetime literal".into());
        }

        Ok(value)
    }

    pub(crate) async fn initialize_schema(&self) -> Result<(), Box<dyn Error>> {
        let transaction = self
            .driver
            .transaction(&self.database, TransactionType::Schema)
            .await?;

        transaction.query(include_str!("graphs/schema.tql")).await?;
        transaction.commit().await?;
        Ok(())
    }

    pub(crate) async fn create_organization(
        &self,
        id: &str,
        name: &str,
        created_at: &str,
    ) -> Result<(), Box<dyn Error>> {
        let query = format!(
            "insert $organization isa organization,              has graph-id {},              has display-name {},              has created-at {};",
            Self::string_literal(id)?,
            Self::string_literal(name)?,
            Self::datetime_literal(created_at)?,
        );

        self.execute_write(&query).await
    }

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
            Self::string_literal(sender_id)?,
            Self::string_literal(recipient_id)?,
            Self::string_literal(id)?,
            Self::datetime_literal(created_at)?,
            Self::string_literal("pending")?,
            Self::string_literal(subject)?,
            Self::string_literal(content)?,
            Self::string_literal(&format!("{id}:delegation"))?,
            Self::datetime_literal(created_at)?,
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
            .map(Self::string_literal)
            .transpose()?
            .map(|id| format!(", $contract isa contract, has graph-id {id}"))
            .unwrap_or_default();

        let contract_role = contract_id
            .map(|_| ", contract: $contract")
            .unwrap_or_default();

        let query = format!(
            "match $subject isa {subject_type}, has graph-id {},              $organization isa organization, has graph-id {}{contract};              insert $context (             {subject_type}: $subject, organization: $organization{contract_role})              isa {relation_type}, has graph-id {}, has created-at {};",
            Self::string_literal(subject_id)?,
            Self::string_literal(organization_id)?,
            Self::string_literal(&format!("{subject_id}:context"))?,
            Self::datetime_literal(created_at)?,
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
            Self::string_literal(id)?,
            Self::string_literal(status)?,
            Self::string_literal(report)?,
            Self::date_literal(updated_at)?,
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
            Self::string_literal(collaborator_id)?,
            Self::string_literal(id)?,
            Self::datetime_literal(created_at)?,
            Self::string_literal(model)?,
            Self::string_literal(persona)?,
            Self::string_literal("running")?,
            Self::string_literal(&format!("{id}:execution"))?,
            Self::datetime_literal(created_at)?,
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
            Self::string_literal(id)?,
            Self::string_literal(status)?,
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
            Self::string_literal(session_id)?,
            Self::string_literal(id)?,
            Self::datetime_literal(created_at)?,
            Self::string_literal(action)?,
            success,
            Self::string_literal(output)?,
            Self::string_literal(&format!("{id}:relation"))?,
            Self::datetime_literal(created_at)?,
        );

        self.execute_write(&query).await
    }

    pub(crate) async fn create_collaborator(
        &self,
        id: &str,
        kind: &str,
        created_at: &str,
    ) -> Result<(), Box<dyn Error>> {
        let kind = match kind {
            "human" | "artificial_intelligence" => kind,
            _ => return Err("Invalid collaborator kind".into()),
        };

        self.insert_entity(
            "collaborator",
            id,
            created_at,
            &[("collaborator-kind", Self::string_literal(kind)?)],
        )
        .await
    }

    pub(crate) async fn create_service(
        &self,
        id: &str,
        name: &str,
        kind: &str,
        created_at: &str,
    ) -> Result<(), Box<dyn Error>> {
        self.insert_entity(
            "service",
            id,
            created_at,
            &[
                ("display-name", Self::string_literal(name)?),
                ("service-kind", Self::string_literal(kind)?),
            ],
        )
        .await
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
            Self::string_literal(responsibility_id)?,
        );

        for permission in permissions {
            query.push_str(&format!(
                ", has permission-name {}",
                Self::string_literal(permission)?,
            ));
        }

        query.push(';');
        self.execute_write(&query).await
    }

    pub(crate) async fn create_position(
        &self,
        id: &str,
        name: &str,
        created_at: &str,
    ) -> Result<(), Box<dyn Error>> {
        self.insert_entity(
            "position",
            id,
            created_at,
            &[("display-name", Self::string_literal(name)?)],
        )
        .await
    }

    pub(crate) async fn create_responsibility(
        &self,
        id: &str,
        name: &str,
        created_at: &str,
    ) -> Result<(), Box<dyn Error>> {
        self.insert_entity(
            "responsibility",
            id,
            created_at,
            &[("display-name", Self::string_literal(name)?)],
        )
        .await
    }

    pub(crate) async fn assign_position_responsibility(
        &self,
        position_id: &str,
        responsibility_id: &str,
    ) -> Result<(), Box<dyn Error>> {
        let query = format!(
            "match $position isa position, has graph-id {},              $responsibility isa responsibility, has graph-id {};              insert $assignment (position: $position, responsibility: $responsibility)              isa position-responsibility;",
            Self::string_literal(position_id)?,
            Self::string_literal(responsibility_id)?,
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
            .map(Self::date_literal)
            .transpose()?
            .map(|value| format!(", has ends-at {value}"))
            .unwrap_or_default();

        let query = format!(
            "match $organization isa organization, has graph-id {},              $collaborator isa collaborator, has graph-id {};              insert $contract (organization: $organization, collaborator: $collaborator)              isa contract, has graph-id {}, has created-at {}, has starts-at {},              has contract-terms {}{};",
            Self::string_literal(organization_id)?,
            Self::string_literal(collaborator_id)?,
            Self::string_literal(id)?,
            Self::datetime_literal(created_at)?,
            Self::date_literal(starts_at)?,
            Self::string_literal(terms)?,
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
            Self::string_literal(contract_id)?,
            Self::string_literal(id)?,
            Self::date_literal(decision_date)?,
            sequence,
            Self::string_literal(status)?,
            Self::string_literal(reason)?,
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
            .map(Self::date_literal)
            .transpose()?
            .map(|value| format!(", has ends-at {value}"))
            .unwrap_or_default();

        let query = format!(
            "match $contract isa contract, has graph-id {},              $target isa {target_type}, has graph-id {};              insert $assignment (contract: $contract, target: $target)              isa contract-assignment, has graph-id {}, has starts-at {},              has attributed-at {}{};",
            Self::string_literal(contract_id)?,
            Self::string_literal(target_id)?,
            Self::string_literal(id)?,
            Self::date_literal(starts_at)?,
            Self::date_literal(attributed_at)?,
            end,
        );

        self.execute_write(&query).await
    }

    pub(crate) async fn rename_organization(
        &self,
        id: &str,
        name: &str,
    ) -> Result<(), Box<dyn Error>> {
        let query = format!(
            "match $organization isa organization,              has graph-id {},              has display-name $previous;              delete has $previous of $organization;              insert $organization has display-name {};",
            Self::string_literal(id)?,
            Self::string_literal(name)?,
        );

        self.execute_write(&query).await
    }

    async fn insert_entity(
        &self,
        entity_type: &str,
        id: &str,
        created_at: &str,
        attributes: &[(&str, String)],
    ) -> Result<(), Box<dyn Error>> {
        let mut query = format!(
            "insert $entity isa {entity_type}, has graph-id {}, has created-at {}",
            Self::string_literal(id)?,
            Self::datetime_literal(created_at)?,
        );

        for (attribute, value) in attributes {
            query.push_str(&format!(", has {attribute} {value}"));
        }

        query.push(';');
        self.execute_write(&query).await
    }

    pub(crate) async fn read_task_delegations(
        &self,
    ) -> Result<Vec<String>, Box<dyn Error>> {
        self.execute_read_documents(
            "match $task isa task;              $delegation (sender: $sender, recipient: $recipient, task: $task)              isa task-delegation;              fetch {              \"task\": $task.*,              \"sender-id\": $sender.graph-id,              \"recipient-id\": $recipient.graph-id              };",
        )
        .await
    }

    pub(crate) async fn read_session_results(
        &self,
    ) -> Result<Vec<String>, Box<dyn Error>> {
        self.execute_read_documents(
            "match $session isa session;              $result (session: $session, action: $action)              isa session-action-result;              fetch {              \"session\": $session.*,              \"action\": $action.*              };",
        )
        .await
    }

    pub(crate) async fn read_tasks(&self) -> Result<Vec<String>, Box<dyn Error>> {
        self.execute_read_documents(
            "match $task isa task; fetch { $task.* };",
        )
        .await
    }

    pub(crate) async fn read_sessions(&self) -> Result<Vec<String>, Box<dyn Error>> {
        self.execute_read_documents(
            "match $session isa session; fetch { $session.* };",
        )
        .await
    }

    pub(crate) async fn execute_read_documents(
        &self,
        query: &str,
    ) -> Result<Vec<String>, Box<dyn Error>> {
        let transaction = self
            .driver
            .transaction(&self.database, TransactionType::Read)
            .await?;

        let documents = transaction
            .query(query)
            .await?
            .into_documents()
            .try_collect::<Vec<_>>()
            .await?;

        Ok(documents
            .into_iter()
            .map(|document| document.into_json().to_string())
            .collect())
    }

    pub(crate) async fn execute_write(&self, query: &str) -> Result<(), Box<dyn Error>> {
        let transaction = self
            .driver
            .transaction(&self.database, TransactionType::Write)
            .await?;

        transaction.query(query).await?;
        transaction.commit().await?;
        Ok(())
    }
}
