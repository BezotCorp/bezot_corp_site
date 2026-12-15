use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize)]
pub(crate) struct GitHubAppCredentials {
    app_id_environment: String,
    private_key_environment: String,
    installation_id: u64,
}

impl GitHubAppCredentials {
    pub(crate) fn new(
        app_id_environment: String,
        private_key_environment: String,
        installation_id: u64,
    ) -> Self {
        Self {
            app_id_environment,
            private_key_environment,
            installation_id,
        }
    }

    pub(crate) fn app_id_environment(&self) -> &str {
        &self.app_id_environment
    }

    pub(crate) fn private_key_environment(&self) -> &str {
        &self.private_key_environment
    }

    pub(crate) fn installation_id(&self) -> u64 {
        self.installation_id
    }

    pub(crate) fn is_complete(&self) -> bool {
        !self.app_id_environment.trim().is_empty()
            && !self.private_key_environment.trim().is_empty()
            && self.installation_id != 0
    }
}
