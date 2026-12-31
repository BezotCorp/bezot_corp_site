/// A logical view over independent records. Archived does not mean erased
/// or inaccessible; an available appeal can return a case to the active view.
pub(crate) enum ListSelection {
    All,
    Unread,
    Active,
    Archived,
}

impl ListSelection {
    pub(crate) fn includes(&self, unread: bool, archived: bool) -> bool {
        match self {
            Self::All => true,
            Self::Unread => unread,
            Self::Active => !archived,
            Self::Archived => archived,
        }
    }
}
