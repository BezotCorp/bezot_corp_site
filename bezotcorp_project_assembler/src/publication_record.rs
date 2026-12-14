use serde::{Deserialize, Serialize};
use time::{
    Date,
    format_description::well_known::Iso8601,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PublicationRecord {
    fingerprint: String,
    last_modified: String,
}

impl PublicationRecord {
    pub(crate) fn new(fingerprint: String, date: Date) -> Self {
        Self {
            fingerprint,
            last_modified: date.to_string(),
        }
    }

    pub(crate) fn matches(&self, fingerprint: &str) -> bool {
        self.fingerprint == fingerprint
    }

    pub(crate) fn last_modified(&self) -> &str {
        &self.last_modified
    }

    pub(crate) fn is_valid(&self, today: Date) -> bool {
        self.fingerprint.len() == 64
            && self.fingerprint.bytes().all(|byte| {
                byte.is_ascii_digit()
                    || (b'a'..=b'f').contains(&byte)
            })
            && Date::parse(&self.last_modified, &Iso8601::DEFAULT)
                .is_ok_and(|date| date <= today)
    }
}
