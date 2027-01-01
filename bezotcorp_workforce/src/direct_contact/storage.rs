use std::{
    collections::BTreeMap,
    fs::{File as LockFile, OpenOptions, TryLockError},
    hash::{DefaultHasher, Hash, Hasher},
    io,
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

use bezotcorp_common_graph::NodeId;
use bezotcorp_site_common::invalid_data;
use serde_json::{Value, json};

use crate::direct_contact::{
    contact_index::ContactIndex, list_selection::ListSelection, operation::Operation,
    private_record_store::PrivateRecordStore, record::Record,
};

const MAXIMUM_RECORD_BYTES: usize = 96 * 1024;
// Subjects are user-provided; bound the encoded listing for model clients.
const PAGE_SIZE: usize = 3;

/// Service-owned storage, never placed inside a collaborator or organization
/// directory. The lock is held for the lifetime of the service.
pub(crate) struct Storage {
    directory: PathBuf,
    owner: u32,
    records: PrivateRecordStore,
    contacts: BTreeMap<String, ContactIndex>,
    // Intentionally retained for the entire lifetime of Storage.
    // Prevents concurrent access to the same storage.
    _lock: LockFile,
}

impl Storage {
    pub(crate) fn open(path: &Path) -> io::Result<Self> {
        let metadata = path.symlink_metadata()?;
        let owner = metadata.uid();
        Self::require_directory(path, owner)?;
        if metadata.mode() & 0o077 != 0 {
            return Err(io::Error::other(
                "Direct contact storage must be private (0700)",
            ));
        }

        let lock_path = path.join("service.lock");
        match lock_path.symlink_metadata() {
            Ok(_) => Self::require_file(&lock_path, owner, true)?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .open(&lock_path)?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => {
                return Err(io::Error::new(
                    io::ErrorKind::WouldBlock,
                    "Direct contact service already running",
                ));
            }
            Err(TryLockError::Error(error)) => return Err(error),
        }
        Self::require_file(&lock_path, owner, true)?;

        // No migration or silent replacement of an earlier private store.
        for name in ["direct-contact-records.json", "governance-records.json"] {
            match path.join(name).symlink_metadata() {
                Ok(_) => {
                    return Err(invalid_data(
                        "Existing aggregate private store; this layout requires a fresh private root",
                    ));
                }
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
        }

        let records = PrivateRecordStore::open(path, "contacts", owner, MAXIMUM_RECORD_BYTES)?;
        let mut contacts = BTreeMap::new();
        for id in records.ids()? {
            let record = Self::load_record(&records, &id)?;
            contacts.insert(id, ContactIndex::new(&record));
        }
        Ok(Self {
            directory: path.to_path_buf(),
            owner,
            records,
            contacts,
            _lock: lock,
        })
    }

    pub(crate) fn owner(&self) -> u32 {
        self.owner
    }

    /// Reject symlinked and externally writable paths, including ancestors.
    /// The service account and system administrator are the trust boundary.
    pub(crate) fn require_directory(path: &Path, owner: u32) -> io::Result<()> {
        if !path.is_absolute() || path.canonicalize()?.as_path() != path {
            return Err(io::Error::other(
                "Direct contact paths must be canonical absolute paths",
            ));
        }

        for ancestor in path.ancestors() {
            let metadata = ancestor.symlink_metadata()?;
            if !metadata.file_type().is_dir()
                || metadata.mode() & 0o022 != 0
                || (metadata.uid() != owner && metadata.uid() != 0)
            {
                return Err(io::Error::other("Untrusted direct contact directory"));
            }
        }
        Ok(())
    }

    pub(crate) fn require_file(path: &Path, owner: u32, private: bool) -> io::Result<()> {
        let parent = path
            .parent()
            .ok_or_else(|| invalid_data("Missing file parent"))?;
        Self::require_directory(parent, owner)?;
        let metadata = path.symlink_metadata()?;
        let forbidden = if private { 0o077 } else { 0o022 };

        if !metadata.file_type().is_file()
            || metadata.mode() & forbidden != 0
            || metadata.nlink() != 1
            || (metadata.uid() != owner && (private || metadata.uid() != 0))
        {
            return Err(io::Error::other("Untrusted direct contact file"));
        }
        Ok(())
    }

    pub(crate) fn record_store(
        &self,
        name: &str,
        maximum: usize,
    ) -> io::Result<PrivateRecordStore> {
        PrivateRecordStore::open(&self.directory, name, self.owner, maximum)
    }

    pub(crate) fn notification_stamp(&self, actor: NodeId, direction: NodeId) -> Option<u64> {
        let mut digest = DefaultHasher::new();
        let mut count = 0usize;
        for (id, contact) in &self.contacts {
            if contact.visible(actor, direction)
                && let Some(status) = contact.notification(actor)
            {
                (id, status).hash(&mut digest);
                count += 1;
            }
        }
        (count != 0).then(|| digest.finish())
    }

    pub(crate) fn execute(
        &mut self,
        actor: NodeId,
        recipient: NodeId,
        operation: Operation,
    ) -> io::Result<Value> {
        match operation {
            Operation::List { offset } => {
                Ok(self.list(actor, recipient, offset, ListSelection::All))
            }
            Operation::ListUpdates { offset } => {
                Ok(self.list(actor, recipient, offset, ListSelection::Unread))
            }
            Operation::ListActive { offset } => {
                Ok(self.list(actor, recipient, offset, ListSelection::Active))
            }
            Operation::ListArchived { offset } => {
                Ok(self.list(actor, recipient, offset, ListSelection::Archived))
            }
            Operation::Read { id } => self.find(actor, recipient, &id)?.value(actor),
            Operation::Submit { subject, message } => {
                for (id, contact) in &self.contacts {
                    if contact.candidate(actor, recipient, &subject) {
                        let record = Self::load_record(&self.records, id)?;
                        if record.repeats(actor, recipient, &subject, &message) {
                            return Ok(record.summary(actor));
                        }
                    }
                }
                let record = Record::new(actor, recipient, &subject, &message)?;
                let result = record.summary(actor);
                self.persist(&record, true)?;
                Ok(result)
            }
            Operation::Cancel { id, reason } => {
                let mut record = self.find(actor, recipient, &id)?;
                record.cancel(actor, &reason)?;
                let result = record.summary(actor);
                self.persist(&record, false)?;
                Ok(result)
            }
            Operation::Respond {
                id,
                accepted,
                response,
            } => {
                let mut record = self.find(actor, recipient, &id)?;
                record.respond(actor, recipient, accepted, &response)?;
                let result = record.summary(actor);
                self.persist(&record, false)?;
                Ok(result)
            }
            Operation::Acknowledge { id, status } => {
                let mut record = self.find(actor, recipient, &id)?;
                record.acknowledge(actor, &status)?;
                let result = record.summary(actor);
                self.persist(&record, false)?;
                Ok(result)
            }
            Operation::NotificationStamp
            | Operation::OfferNotificationDelivery
            | Operation::CompleteNotificationDelivery { .. }
            | Operation::ReadDocumentPage { .. }
            | Operation::Governance { .. }
            | Operation::Professional { .. }
            | Operation::Individual { .. } => Err(io::Error::other(
                "Operation requires its authenticated dispatcher",
            )),
        }
    }

    fn list(
        &self,
        actor: NodeId,
        recipient: NodeId,
        offset: usize,
        selection: ListSelection,
    ) -> Value {
        let visible = self.contacts.values().rev().filter(|contact| {
            contact.visible(actor, recipient)
                && selection.includes(contact.unread(actor), contact.archived())
        });
        let count = visible.clone().count();
        let entries = visible
            .skip(offset)
            .take(PAGE_SIZE)
            .map(|contact| contact.summary(actor))
            .collect::<Vec<_>>();
        json!({ "count": count, "offset": offset, "requests": entries })
    }

    fn find(&self, actor: NodeId, recipient: NodeId, id: &str) -> io::Result<Record> {
        let denied = || {
            io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Direct contact operation denied",
            )
        };
        if !self
            .contacts
            .get(id)
            .is_some_and(|contact| contact.visible(actor, recipient))
        {
            return Err(denied());
        }
        let record = Self::load_record(&self.records, id)?;
        if !record.visible(actor, recipient) {
            return Err(denied());
        }
        Ok(record)
    }

    fn load_record(records: &PrivateRecordStore, id: &str) -> io::Result<Record> {
        let record: Record = records
            .read(id)?
            .ok_or_else(|| invalid_data("Indexed direct contact is missing"))?;
        if record.id() != id {
            return Err(invalid_data("Direct contact identifier mismatch"));
        }
        record.validate()?;
        Ok(record)
    }

    fn persist(&mut self, record: &Record, new: bool) -> io::Result<()> {
        record.validate()?;
        let contact = ContactIndex::new(record);
        let contacts = &mut self.contacts;
        self.records.write(record.id(), record, new, || {
            contacts.insert(record.id().to_owned(), contact);
        })
    }
}
