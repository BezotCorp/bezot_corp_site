use std::error::Error;

use crate::typedb_connection::Connection;

impl Connection {
    pub(crate) async fn read_contracts(
        &self,
    ) -> Result<Vec<String>, Box<dyn Error>> {
        self.execute_read_documents(
            "match $contract isa contract; fetch { $contract.* };",
        )
        .await
    }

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
}
