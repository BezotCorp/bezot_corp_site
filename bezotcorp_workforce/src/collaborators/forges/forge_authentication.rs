use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(tag = "type")]
pub(crate) enum ForgeAuthentication {
    #[serde(rename = "github_cli")]
    GitHubCli,

    #[serde(rename = "token_environment")]
    TokenEnvironment {
        variable: String,
    },

    #[serde(rename = "github_app")]
    GitHubApp {
        app_id_environment: String,
        private_key_environment: String,
        installation_id: u64,
    },
}
