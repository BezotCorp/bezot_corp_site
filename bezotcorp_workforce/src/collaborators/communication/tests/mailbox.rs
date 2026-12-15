use std::{env, fs, io};

use bezotcorp_site_common::new_uuid;

use crate::collaborators::communication::{Mailbox, Message, MessageKind};

#[test]
fn delivered_message_survives_reopening() -> io::Result<()> {
    let root = env::temp_dir().join(format!("workforce-mailbox-{}", new_uuid()));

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
    assert!(Message::new(
        "editor",
        "editor",
        "Translation",
        "Review this article",
        MessageKind::Delegation,
        None,
    )
    .is_err());
}
