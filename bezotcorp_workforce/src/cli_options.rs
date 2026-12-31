use std::env;
use std::io;
use std::path::PathBuf;

use bezotcorp_common_graph::{EdgeId, NodeId, ValidityPeriod};
use bezotcorp_site_common::CalendarDate;

use crate::administration::Administration;
use crate::collaborators::{
    ForgeAuthentication, ForgeConfiguration, ForgeKind, GitHubAppCredentials, Registry,
};
use crate::invalid_input::invalid_input;

pub(crate) struct CliOptions<'a> {
    values: &'a [String],
}

impl<'a> CliOptions<'a> {
    pub(crate) fn new(values: &'a [String]) -> Self {
        Self { values }
    }

    pub(crate) fn has(&self, name: &str) -> bool {
        self.values.iter().any(|value| value == name)
    }

    pub(crate) fn optional(&self, name: &str) -> Option<String> {
        self.values
            .iter()
            .position(|value| value == name)
            .and_then(|index| self.values.get(index + 1))
            .cloned()
    }

    pub(crate) fn required(&self, name: &str) -> io::Result<String> {
        self.optional(name)
            .ok_or_else(|| invalid_input(format!("missing required option {name}")))
    }

    pub(crate) fn page_offset(&self) -> io::Result<usize> {
        self.optional("--offset")
            .map(|value| {
                value
                    .parse::<usize>()
                    .map_err(|_| invalid_input("Invalid offset"))
            })
            .transpose()
            .map(|value| value.unwrap_or(0))
    }

    pub(crate) fn registry(&self) -> io::Result<Registry> {
        let root = match self.optional("--root") {
            Some(value) => PathBuf::from(value),

            None => match env::var_os("BEZOTCORP_WORKFORCE_HOME") {
                Some(value) => PathBuf::from(value),

                None => Self::home_directory()?.join(".bezotcorp").join("workforce"),
            },
        };

        if root.as_os_str().is_empty() {
            return Err(invalid_input("Empty Workforce root directory"));
        }

        Registry::open(&root)
    }

    pub(crate) fn node(&self, name: &str) -> io::Result<NodeId> {
        NodeId::parse(&self.required(name)?)
            .map_err(|_| invalid_input(format!("Invalid identifier for {name}")))
    }

    pub(crate) fn edge(&self, name: &str) -> io::Result<EdgeId> {
        EdgeId::parse(&self.required(name)?)
            .map_err(|_| invalid_input(format!("Invalid identifier for {name}")))
    }

    pub(crate) fn organization(&self) -> io::Result<NodeId> {
        self.node("--organization-id")
    }

    pub(crate) fn end_date(&self) -> io::Result<Option<CalendarDate>> {
        self.has("--ends-at")
            .then(|| CalendarDate::parse(&self.required("--ends-at")?))
            .transpose()
    }

    pub(crate) fn start_date(&self) -> io::Result<Option<CalendarDate>> {
        self.has("--starts-at")
            .then(|| CalendarDate::parse(&self.required("--starts-at")?))
            .transpose()
    }

    /// `--starts-at`, today by default, to the optional `--ends-at`.
    pub(crate) fn period(&self, today: CalendarDate) -> io::Result<ValidityPeriod> {
        ValidityPeriod::new(self.start_date()?.unwrap_or(today), self.end_date()?)
    }

    /// The decision `--actor` takes in the organization, and its `--reason`.
    pub(crate) fn administration<'b>(
        &self,
        registry: &'b Registry,
    ) -> io::Result<Administration<'b>> {
        Administration::open(
            registry,
            self.organization()?,
            &self.required("--actor")?,
            &self.required("--reason")?,
        )
    }

    pub(crate) fn collaborator_directory(&self) -> io::Result<PathBuf> {
        let directory = self.optional("--state-dir");
        let key = self.optional("--collaborator");

        match (directory, key) {
            (Some(directory), None) => {
                if directory.trim().is_empty() {
                    return Err(invalid_input("Empty collaborator state directory"));
                }

                Ok(PathBuf::from(directory))
            }

            (None, Some(key)) => {
                self.registry()?.directory(&key)
            }

            (Some(_), Some(_)) => Err(invalid_input("Choose either --state-dir or --collaborator")),

            (None, None) => Err(invalid_input("Missing --collaborator or --state-dir")),
        }
    }

    /// What the collaborator keeps for `--organization-id`.
    pub(crate) fn professional_directory(&self) -> io::Result<PathBuf> {
        let organization = self.organization()?;

        if self.has("--state-dir") {
            let directory = self.collaborator_directory()?;

            if !directory.is_dir() {
                return Err(invalid_input("Unknown collaborator state directory"));
            }

            return Registry::partition(&directory, organization);
        }

        self.registry()?
            .professional_directory(&self.required("--collaborator")?, organization)
    }

    pub(crate) fn forge_configuration(
        &self,
        provider_option: &str,
    ) -> io::Result<ForgeConfiguration> {
        let provider = self
            .optional(provider_option)
            .unwrap_or_else(|| "github".to_string());
        let kind = ForgeKind::parse(&provider)?;

        let base_url = self
            .optional("--forge-url")
            .unwrap_or_else(|| kind.default_base_url().unwrap_or_default().to_string());

        if base_url.is_empty() {
            return Err(invalid_input("Gitea requires --forge-url"));
        }

        let authentication = if let Some(app_id_environment) = self.optional("--forge-app-id-env") {
            let private_key_environment = self.required("--forge-private-key-env")?;

            let installation_id = self
                .required("--forge-installation-id")?
                .parse::<u64>()
                .map_err(|_| invalid_input("Invalid GitHub App installation id"))?;

            ForgeAuthentication::GitHubApp(GitHubAppCredentials::new(
                app_id_environment,
                private_key_environment,
                installation_id,
            ))
        } else if let Some(variable) = self.optional("--forge-token-env") {
            ForgeAuthentication::TokenEnvironment { variable }
        } else {
            ForgeAuthentication::GitHubCli
        };

        ForgeConfiguration::new(kind, &base_url, authentication)
    }

    fn home_directory() -> io::Result<PathBuf> {
        if let Some(value) = env::var_os("HOME") {
            return Ok(PathBuf::from(value));
        }

        if let Some(value) = env::var_os("USERPROFILE") {
            return Ok(PathBuf::from(value));
        }

        match (env::var_os("HOMEDRIVE"), env::var_os("HOMEPATH")) {
            (Some(drive), Some(path)) => {
                let mut home = PathBuf::from(drive);
                home.push(path);
                Ok(home)
            }
            _ => Err(io::Error::other("Unable to locate the user home directory")),
        }
    }
}
