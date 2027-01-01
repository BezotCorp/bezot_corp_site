use std::{error::Error, io};

use bezotcorp_common_graph::{
    AdministrativeAct, AuthorizationOperations, DecisionOperations, NodeId, Transaction,
};
use bezotcorp_site_common::{CalendarDate, Timestamp, today_yyyy_mm_dd};

use crate::collaborators::{AdministrativeNotification, DirectoryLock, Registry};

/// Decisions one collaborator takes for one organization.
///
/// Whoever decides, human or not, must hold the administration permission in
/// that organization. It is checked in the very transaction that applies the
/// decision, so a collaborator without it, or suspended, can neither give
/// themselves anything nor lift their own suspension.
pub(crate) struct Administration<'a> {
    registry: &'a Registry,
    act: AdministrativeAct,
    author: NodeId,
}

impl<'a> Administration<'a> {
    pub(crate) const PERMISSION: &'static str = "administer_organization";

    pub(crate) fn open(
        registry: &'a Registry,
        organization: NodeId,
        author: &str,
        reason: &str,
    ) -> io::Result<Self> {
        let author = registry.collaborator_id(author)?;

        Ok(Self {
            registry,
            act: AdministrativeAct::new(organization, Some(author), reason)?,
            author,
        })
    }

    pub(crate) fn organization(&self) -> NodeId {
        self.act.organization()
    }

    pub(crate) fn today() -> io::Result<CalendarDate> {
        CalendarDate::parse(&today_yyyy_mm_dd())
    }

    /// Checks the authority of the author without deciding anything.
    pub(crate) fn authorize(&self) -> io::Result<()> {
        self.registry
            .graph()?
            .read(async |transaction| self.require(transaction).await)
    }

    /// Takes a decision that concerns no collaborator in particular.
    pub(crate) fn execute<T>(
        &self,
        operation: impl AsyncFn(&Transaction, &AdministrativeAct) -> Result<T, Box<dyn Error>>,
    ) -> io::Result<T> {
        let lock = self.begin()?;

        let result = self.apply(operation);
        drop(lock);
        result
    }

    /// Takes a decision about a collaborator and tells them.
    pub(crate) fn decide<T>(
        &self,
        key: &str,
        kind: &str,
        event: &str,
        operation: impl AsyncFn(&Transaction, &AdministrativeAct) -> Result<T, Box<dyn Error>>,
    ) -> io::Result<T> {
        let collaborator = self.registry.collaborator_id(key)?;
        let lock = self.begin()?;
        let notification =
            AdministrativeNotification::new(self.organization(), collaborator, kind, event)
                .graph_backed();

        notification.save(self.registry.root())?;

        let result = self.registry.graph()?.write(async |transaction| {
            self.require(transaction).await?;
            let result = operation(transaction, &self.act).await?;
            DecisionOperations::new(transaction)
                .confirm(self.organization(), notification.id())
                .await?;
            Ok(result)
        });

        if result.is_ok()
            && let Err(error) = notification.deliver(self.registry)
        {
            eprintln!("administrative notification postponed: {error}");
        }

        // Even a reported failure can have an uncertain commit outcome.
        // Recovery checks the durable receipt rather than guessing.
        drop(lock);
        result
    }

    /// Same as `decide` for a decision kept outside the graph. The operation
    /// checks the authority of the author.
    pub(crate) fn announce<T>(
        &self,
        key: &str,
        kind: &str,
        event: &str,
        operation: impl FnOnce() -> io::Result<T>,
    ) -> io::Result<T> {
        let collaborator = self.registry.collaborator_id(key)?;
        let lock = self.begin()?;
        let notification =
            AdministrativeNotification::new(self.organization(), collaborator, kind, event);

        notification.save(self.registry.root())?;

        let result = match operation() {
            Ok(result) => {
                // The decision stands. What fails here is done again by the
                // next administrative operation or by the sessions.
                let told = notification.deliver(self.registry);

                if let Err(error) = told {
                    eprintln!("administrative notification postponed: {error}");
                }

                Ok(result)
            }

            Err(error) => {
                // After any other failure, the decision may have been
                // committed: the notification stays to be delivered.
                if Self::is_refusal(&error)
                    && let Err(failure) = notification.discard(self.registry.root())
                {
                    eprintln!("administrative notification not discarded: {failure}");
                }

                Err(error)
            }
        };

        drop(lock);
        result
    }

    /// Delivers the notifications left by an interrupted operation. An
    /// operation in progress takes care of its own.
    pub(crate) fn recover_notifications(registry: &Registry) -> io::Result<()> {
        match DirectoryLock::tool_administration(registry.root()) {
            Ok(_lock) => AdministrativeNotification::deliver_pending(registry),
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => Ok(()),
            Err(error) => Err(error),
        }
    }

    fn begin(&self) -> io::Result<DirectoryLock> {
        let lock = DirectoryLock::tool_administration(self.registry.root())?;

        if let Err(error) = AdministrativeNotification::deliver_pending(self.registry) {
            eprintln!("administrative notification postponed: {error}");
        }

        Ok(lock)
    }

    fn apply<T>(
        &self,
        operation: impl AsyncFn(&Transaction, &AdministrativeAct) -> Result<T, Box<dyn Error>>,
    ) -> io::Result<T> {
        self.registry.graph()?.write(async |transaction| {
            self.require(transaction).await?;
            operation(transaction, &self.act).await
        })
    }

    fn is_refusal(error: &io::Error) -> bool {
        matches!(
            error.kind(),
            io::ErrorKind::PermissionDenied
                | io::ErrorKind::NotFound
                | io::ErrorKind::AlreadyExists
                | io::ErrorKind::InvalidInput
                | io::ErrorKind::InvalidData
        )
    }

    async fn require(&self, transaction: &Transaction) -> Result<(), Box<dyn Error>> {
        AuthorizationOperations::new(transaction)
            .require(
                self.act.organization(),
                self.author,
                Self::PERMISSION,
                &Self::today()?,
                Timestamp::now(),
            )
            .await
    }
}
