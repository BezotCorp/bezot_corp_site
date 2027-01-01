use std::io;

use crate::collaborators::{DirectoryLock, IndividualSession, Registry};
use crate::direct_contact::Client;

/// A private wake-up is coordinated under the individual's session lock,
/// using delivery state owned by the authenticated private service.
pub(crate) struct PrivateAttention;

impl PrivateAttention {
    pub(crate) fn poll(team: &Registry, model: &str, keys: &[String]) -> io::Result<()> {
        let mut failed = false;
        for key in keys {
            match Self::visit(team, model, key) {
                Ok(()) => {}
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {}
                Err(_) => failed = true,
            }
        }
        if failed {
            Err(io::Error::other(
                "Private session or notification scan unavailable",
            ))
        } else {
            Ok(())
        }
    }

    fn visit(team: &Registry, model: &str, key: &str) -> io::Result<()> {
        let actor = team.collaborator_id(key)?;
        let Some(client) = Client::optional(team.root(), actor) else {
            return Ok(());
        };
        let directory = team.worker_directory(key)?;
        // Acquire before consulting the delivery state and retain until the
        // completion is recorded. Other organization schedulers share this lock.
        let lock = DirectoryLock::session(&directory)?;
        let Some(ticket) = client.offer_notification_delivery()? else {
            return Ok(());
        };
        let session = IndividualSession::run_locked(&directory, model, Some(&client), true);
        let completion = client.complete_notification_delivery(&ticket, session.is_ok());
        let result = session.and(completion);
        drop(lock);
        result
    }
}
