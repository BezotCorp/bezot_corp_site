mod mailbox;
mod message;
mod message_kind;

#[cfg(test)]
mod tests;

pub(crate) use mailbox::Mailbox;
pub(crate) use message::Message;
pub(crate) use message_kind::MessageKind;
