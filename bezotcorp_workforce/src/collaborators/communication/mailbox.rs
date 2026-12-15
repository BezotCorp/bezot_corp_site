use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use bezotcorp_site_common::invalid_data;
use bezotcorp_site_filesystem::{
    Directory, File, RelativePath,
};

use crate::collaborators::attention::Attention;
use crate::collaborators::communication::Message;
use crate::collaborators::session_lock::SessionLock;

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
            return Err(io::Error::other(
                "Invalid mailbox directory",
            ));
        }

        Ok(Self { root })
    }

    pub(crate) fn deliver(
        &self,
        message: Message,
    ) -> io::Result<Value> {
        let _lock = SessionLock::acquire(&self.root)?;
        let mut messages = self.load()?;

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

        let directory = self.root.parent().ok_or_else(|| {
            io::Error::other("Invalid mailbox root")
        })?;

        if let Err(error) = Attention::notify(
            directory,
            "message",
            &id,
        ) {
            eprintln!("attention notification failed: {error}");
        }

        Ok(result)
    }

    pub(crate) fn context(&self) -> io::Result<Value> {
        let messages = self.load()?;

        let unread = messages.iter()
            .filter(|message| !message.is_read())
            .count();

        let recent: Vec<_> = messages.iter()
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

    pub(crate) fn list(
        &self,
        offset: usize,
    ) -> io::Result<Value> {
        let messages = self.load()?;

        let entries: Vec<_> = messages.iter()
            .rev()
            .skip(offset)
            .take(10)
            .map(Message::summary)
            .collect();

        Ok(json!({
            "count": messages.len(),
            "offset": offset,
            "messages": entries,
        }))
    }

    pub(crate) fn read(
        &self,
        id: &str,
    ) -> io::Result<Value> {
        let _lock = SessionLock::acquire(&self.root)?;
        let mut messages = self.load()?;

        let message = messages.iter_mut()
            .find(|message| message.id() == id)
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::NotFound,
                    "Unknown message",
                )
            })?;

        message.mark_read();

        let result = serde_json::to_value(&*message)
            .map_err(invalid_data)?;

        self.save(&messages)?;

        Ok(result)
    }

    pub(crate) fn reply_target(
        &self,
        id: &str,
    ) -> io::Result<(String, String)> {
        let messages = self.load()?;

        let message = messages.iter()
            .find(|message| message.id() == id)
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::NotFound,
                    "Unknown message",
                )
            })?;

        Ok((
            message.sender().to_string(),
            message.subject().to_string(),
        ))
    }

    fn load(&self) -> io::Result<Vec<Message>> {
        let directory = Directory::open(&self.root)?;
        let path = RelativePath::new("inbox.json")?;

        if directory.entry_kind(&path)?.is_none() {
            return Ok(Vec::new());
        }

        let content = File::read(&directory, &path)?;

        if content.len() > MAXIMUM_MAILBOX_BYTES {
            return Err(invalid_data("Mailbox exceeds storage limit"));
        }

        serde_json::from_slice(&content).map_err(invalid_data)
    }

    fn save(&self, messages: &[Message]) -> io::Result<()> {
        let directory = Directory::open(&self.root)?;
        let path = RelativePath::new("inbox.json")?;

        let content = serde_json::to_vec_pretty(messages)
            .map_err(invalid_data)?;

        if content.len() > MAXIMUM_MAILBOX_BYTES {
            return Err(invalid_data("Mailbox exceeds storage limit"));
        }

        File::replace(&directory, &path, &content)
            .map_err(io::Error::from)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io;

    use bezotcorp_site_common::new_uuid;

    use crate::collaborators::communication::{
        Mailbox, Message, MessageKind,
    };

    #[test]
    fn delivered_message_survives_reopening()
        -> io::Result<()>
    {
        let root = std::env::temp_dir().join(
            format!("workforce-mailbox-{}", new_uuid()),
        );

        let result = (|| -> io::Result<()> {
            let mailbox = Mailbox::open(&root)?;

            let message = Message::new(
                "editor",
                "translator",
                "Translation",
                "Please review the English version",
                MessageKind::Delegation,
                None,
            )?;

            let id = message.id().to_string();

            mailbox.deliver(message)?;

            let reopened = Mailbox::open(&root)?;

            assert_eq!(reopened.context()?["unread"], 1);

            let content = reopened.read(&id)?;

            assert_eq!(content["sender"], "editor");
            assert_eq!(reopened.context()?["unread"], 0);

            Ok(())
        })();

        fs::remove_dir_all(&root)?;

        result
    }

    #[test]
    fn self_delegation_is_rejected() {
        assert!(
            Message::new(
                "editor",
                "editor",
                "Translation",
                "Review this article",
                MessageKind::Delegation,
                None,
            ).is_err()
        );
    }
}
