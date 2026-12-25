#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PostMonetization {
    Both,
    FrenchOnly,
    EnglishOnly,
    Nothing,
}

impl PostMonetization {
    pub fn label(self) -> &'static str {
        match self {
            Self::Both => "FR + EN",
            Self::FrenchOnly => "FR uniquement",
            Self::EnglishOnly => "EN uniquement",
            Self::Nothing => "aucun encart",
        }
    }
}
