use std::{
    collections::BTreeMap,
    io,
};

use bezotcorp_site_common::invalid_data;
use bezotcorp_site_filesystem::Sha256Digest;
use serde::{Deserialize, Serialize};
use time::Date;

use crate::publication_record::PublicationRecord;

const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PublicationState {
    schema_version: u32,
    site: String,
    routes: BTreeMap<String, PublicationRecord>,
}

impl PublicationState {
    pub(crate) fn new(site: &str) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            site: site.to_string(),
            routes: BTreeMap::new(),
        }
    }

    pub(crate) fn validate(
        &self,
        site: &str,
        today: Date,
    ) -> io::Result<()> {
        if self.schema_version != SCHEMA_VERSION {
            return Err(invalid_data(
                "Unsupported publication state schema",
            ));
        }

        if self.site != site {
            return Err(invalid_data(
                "Publication state belongs to another site",
            ));
        }

        if self.routes.values().any(|record| !record.is_valid(today)) {
            return Err(invalid_data(
                "Invalid publication state record",
            ));
        }

        Ok(())
    }

    pub(crate) fn register(
        &mut self,
        previous: &Self,
        url: String,
        content: &[u8],
        today: Date,
    ) -> io::Result<()> {
        let fingerprint = Sha256Digest::from_bytes(content).to_string();

        let record = previous
            .routes
            .get(&url)
            .filter(|record| record.matches(&fingerprint));

        let record = match record {
            Some(record) => record.clone(),
            None => PublicationRecord::new(fingerprint, today),
        };

        if self.routes.insert(url.clone(), record).is_some() {
            return Err(invalid_data(format!(
                "Duplicate publication URL: {url}"
            )));
        }

        Ok(())
    }

    pub(crate) fn last_modified(&self, url: &str) -> Option<&str> {
        self.routes.get(url).map(PublicationRecord::last_modified)
    }
}
