use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
};

use serde_json::{Value, json};

use bezotcorp_site_common::invalid_data;
use bezotcorp_site_filesystem::{Directory, File, RelativePath};

use crate::collaborators::{Attention, DirectoryLock, Message, RecordArchive};

const MAXIMUM_MESSAGES: usize = 4096;
const MAXIMUM_MAILBOX_BYTES: usize = 32 * 1024 * 1024;

#[derive(Debug)]
pub(crate) struct Mailbox {
    root: PathBuf,
}

impl Mailbox {
    pub(crate) fn open(directory: &Path) -> io::Result<Self> {
        let root = directory.join("mailbox");

        fs::create_dir_all(&root)?;

        if root.symlink_metadata()?.file_type().is_symlink() {
            return Err(io::Error::other("Invalid mailbox directory"));
        }

        Ok(Self { root })
    }

    pub(crate) fn deliver(&self, message: Message) -> io::Result<Value> {
        message.validate()?;
        let lock = DirectoryLock::session(&self.root)?;
        let mut messages = self.load()?;

        if messages
            .iter()
            .any(|previous| previous.id() == message.id())
            || self.archived(message.id())?.is_some()
        {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "Message identifier already exists",
            ));
        }

        self.archive_read(&mut messages)?;

        if messages.len() >= MAXIMUM_MESSAGES {
            return Err(io::Error::other("Mailbox is full"));
        }

        let id = message.id().to_string();

        let result = json!({
            "id": id,
            "delivered": true,
        });

        messages.push(message);

        self.save(&messages)?;

        if let Err(error) = self.deliver_notifications(&mut messages) {
            eprintln!("attention notification failed: {error}");
        }

        drop(lock);
        Ok(result)
    }

    pub(crate) fn recover_notifications(&self) -> io::Result<()> {
        let lock = DirectoryLock::session(&self.root)?;
        let mut messages = self.load()?;
        self.deliver_notifications(&mut messages)?;
        let result = self.archive_read(&mut messages);
        drop(lock);
        result
    }

    fn deliver_notifications(&self, messages: &mut [Message]) -> io::Result<()> {
        let directory = self
            .root
            .parent()
            .ok_or_else(|| io::Error::other("Invalid mailbox root"))?;

        let mut failure = None;
        for index in 0..messages.len() {
            if messages[index].notification_pending() {
                if let Err(error) = Attention::notify(directory, "message", messages[index].id()) {
                    failure.get_or_insert(error);
                    continue;
                }
                messages[index].mark_notified();
                self.save(messages)?;
            }
        }

        failure.map_or(Ok(()), Err)
    }

    pub(crate) fn context(&self) -> io::Result<Value> {
        let messages = self.load()?;

        let unread = messages.iter().filter(|message| !message.is_read()).count();

        let recent: Vec<_> = messages
            .iter()
            .rev()
            .filter(|message| !message.is_read())
            .take(3)
            .map(Message::summary)
            .collect();

        Ok(json!({
            "unread": unread,
            "recent": recent,
        }))
    }

    pub(crate) fn list(&self, offset: usize) -> io::Result<Value> {
        let messages = self.load()?;

        let archive = RecordArchive::open(&self.root)?;
        let mut records = BTreeMap::new();

        for id in archive.ids()? {
            records.insert(id, None);
        }
        for message in &messages {
            records.insert(message.id().to_string(), Some(message));
        }

        let mut entries = Vec::new();
        for (id, message) in records.iter().rev().skip(offset).take(10) {
            let summary = match message {
                Some(message) => message.summary(),
                None => self
                    .archived(id)?
                    .ok_or_else(|| invalid_data("Missing archived message"))?
                    .summary(),
            };
            entries.push(summary);
        }

        Ok(json!({
            "count": records.len(),
            "offset": offset,
            "messages": entries,
        }))
    }

    pub(crate) fn read(&self, id: &str) -> io::Result<Value> {
        let lock = DirectoryLock::session(&self.root)?;
        let mut messages = self.load()?;

        let Some(message) = messages.iter_mut().find(|message| message.id() == id) else {
            let message = self
                .archived(id)?
                .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Unknown message"))?;
            return serde_json::to_value(message).map_err(invalid_data);
        };

        message.mark_read();

        let result = serde_json::to_value(&*message).map_err(invalid_data)?;

        self.save(&messages)?;

        drop(lock);
        Ok(result)
    }

    pub(crate) fn reply_target(&self, id: &str) -> io::Result<(String, String)> {
        let messages = self.load()?;

        if let Some(message) = messages.iter().find(|message| message.id() == id) {
            return Ok((message.sender().to_string(), message.subject().to_string()));
        }
        let message = self
            .archived(id)?
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Unknown message"))?;
        Ok((message.sender().to_string(), message.subject().to_string()))
    }

    fn archived(&self, id: &str) -> io::Result<Option<Message>> {
        let message = RecordArchive::open(&self.root)?.read::<Message>(id)?;
        if let Some(message) = &message {
            message.validate()?;
            if message.id() != id || !message.is_read() || message.notification_pending() {
                return Err(invalid_data("Invalid archived message"));
            }
        }
        Ok(message)
    }

    fn archive_read(&self, messages: &mut Vec<Message>) -> io::Result<()> {
        let archive = RecordArchive::open(&self.root)?;
        let mut archived = std::collections::BTreeSet::new();
        for message in messages
            .iter()
            .filter(|message| message.is_read() && !message.notification_pending())
        {
            archive.write(message.id(), message)?;
            archived.insert(message.id().to_string());
        }
        if !archived.is_empty() {
            messages.retain(|message| !archived.contains(message.id()));
            self.save(messages)?;
        }
        Ok(())
    }

    fn load(&self) -> io::Result<Vec<Message>> {
        let directory = Directory::open(&self.root)?;
        let path = RelativePath::new("inbox.json")?;

        if directory.entry_kind(&path)?.is_none() {
            return Ok(Vec::new());
        }

        let content = File::read_bounded(&directory, &path, MAXIMUM_MAILBOX_BYTES)?;

        let messages: Vec<Message> = serde_json::from_slice(&content).map_err(invalid_data)?;
        if messages.len() > MAXIMUM_MESSAGES {
            return Err(invalid_data("Too many mailbox messages"));
        }
        let mut ids = std::collections::BTreeSet::new();
        for message in &messages {
            message.validate()?;
            if !ids.insert(message.id()) {
                return Err(invalid_data("Duplicate mailbox message identifier"));
            }
        }
        Ok(messages)
    }

    fn save(&self, messages: &[Message]) -> io::Result<()> {
        let directory = Directory::open(&self.root)?;
        let path = RelativePath::new("inbox.json")?;

        let content = serde_json::to_vec_pretty(messages).map_err(invalid_data)?;

        if content.len() > MAXIMUM_MAILBOX_BYTES {
            return Err(invalid_data("Mailbox exceeds storage limit"));
        }

        File::replace(&directory, &path, &content)?;
        #[cfg(unix)]
        bezotcorp_site_filesystem::Directory::sync(&self.root)?;
        Ok(())
    }
}
