/// Indentation used by pretty-printed JSON documents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JsonIndentation {
    Spaces(u8),
    Tab,
}
