use std::io;

use serde::{Deserialize, Serialize};

use crate::collaborators::forges::ForgeConfiguration;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub(crate) struct ForgeIdentity {
    account: String,
    configuration: ForgeConfiguration,
}

impl ForgeIdentity {
    pub(crate) fn new(
        account: &str,
        configuration: ForgeConfiguration,
    ) -> io::Result<Self> {
        let account = account.trim();

        if account.is_empty() || account.len() > 128 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Invalid forge account",
            ));
        }

        Ok(Self {
            account: account.to_string(),
            configuration,
        })
    }

    pub(crate) fn account(&self) -> &str {
        &self.account
    }

    pub(crate) fn configuration(&self) -> &ForgeConfiguration {
        &self.configuration
    }
}
