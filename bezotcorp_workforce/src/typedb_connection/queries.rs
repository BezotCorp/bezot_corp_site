use std::error::Error;

use futures_util::TryStreamExt;
use typedb_driver::TransactionType;

use super::Connection;

impl Connection {
    pub(crate) async fn read_collaborators(
        &self,
    ) -> Result<Vec<String>, Box<dyn Error>> {
        self.execute_read_documents(
            "match $collaborator isa collaborator; fetch { $collaborator.* };",
        )
        .await
    }

    pub(crate) async fn read_organizations(
        &self,
    ) -> Result<Vec<String>, Box<dyn Error>> {
        self.execute_read_documents(
            "match $organization isa organization; fetch { $organization.* };",
        )
        .await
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
