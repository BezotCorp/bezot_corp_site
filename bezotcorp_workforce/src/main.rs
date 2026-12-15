mod collaborators;
mod tools;

use std::env;
use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::tools::Profile;

use crate::collaborators::{
    ContributionTarget, ForgeAuthentication, ForgeConfiguration, ForgeIdentity,
    ForgeKind, ForgeRegistry, Mailbox, Registry,
    WorkingMemory,
    decline_tool, describe_tools, grant_tool, hire, initialize,
    revoke_tool, run_session,
};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> io::Result<()> {
    let arguments = env::args().skip(1).collect::<Vec<_>>();

    let Some((command, options)) = arguments.split_first() else {
        return Err(usage_error());
    };

    match command.as_str() {
        "work" => {
            let team = open_registry(options)?;
            let model = required_option(options, "--model")?;

            let keys = required_option(options, "--team")?
                .split(',')
                .map(|value| value.trim().to_owned())
                .collect::<Vec<_>>();

            let interval = optional_option(
                options,
                "--interval",
            )
                .map(|value| value.parse::<u64>())
                .transpose()
                .map_err(io::Error::other)?
                .unwrap_or(0);

            collaborators::work(
                &team,
                &model,
                &keys,
                interval,
            )
        }


        "forges" => {
            let directory = collaborator_directory(
                options,
                false,
            )?;

            let forges = ForgeRegistry::open(&directory)?;

            let result = match optional_option(options, "--name") {
                None => forges.list()?,

                Some(name) if has_option(options, "--remove") => {
                    serde_json::json!({
                        "name": name,
                        "removed": forges.remove(&name)?,
                    })
                }

                Some(name) if optional_option(options, "--provider").is_some() => {
                    let account = required_option(options, "--account")?;
                    let configuration = forge_configuration(
                        options,
                        "--provider",
                    )?;

                    forges.set(
                        &name,
                        ForgeIdentity::new(&account, configuration)?,
                    )?;

                    serde_json::json!({
                        "name": name,
                        "configured": true,
                    })
                }

                Some(name) => {
                    serde_json::to_value(forges.get(&name)?)
                        .map_err(io::Error::other)?
                }
            };

            println!(
                "{}",
                serde_json::to_string_pretty(&result)
                    .map_err(io::Error::other)?,
            );

            Ok(())
        }

        "tools" => {
            let team = open_registry(options)?;
            let key = required_option(options, "--collaborator")?;

            let result = if let Some(name) = optional_option(options, "--grant") {
                grant_tool(&team, &key, &name)?
            } else if let Some(name) = optional_option(options, "--revoke") {
                revoke_tool(&team, &key, &name)?
            } else if let Some(name) = optional_option(options, "--decline") {
                decline_tool(&team, &key, &name)?
            } else {
                describe_tools(&team, &key)?
            };

            println!(
                "{}",
                serde_json::to_string_pretty(&result)
                    .map_err(io::Error::other)?,
            );

            Ok(())
        }

        "tasks" => {
            let team = open_registry(options)?;

            let key = required_option(
                options,
                "--collaborator",
            )?;

            team.directory(&key)?;

            let action = match optional_option(
                options,
                "--id",
            ) {
                Some(id) => serde_json::json!({
                    "type": "read_task",
                    "id": id,
                }),

                None => serde_json::json!({
                    "type": "list_tasks",
                    "offset": page_offset(options)?,
                }),
            };

            println!("{}", team.tasks(&key, &action)?);

            Ok(())
        }

        "hire" => {
            let model = required_option(options, "--model")?;
            let organization = required_option(
                options,
                "--organization",
            )?;
            let role = required_option(options, "--role")?;
            let profile = Profile::parse(
                &required_option(options, "--profile")?,
            )?;

            if organization.trim().is_empty()
                || role.trim().is_empty()
                || model.trim().is_empty()
            {
                return Err(invalid_input(
                    "Missing hiring information",
                ));
            }

            let directory = collaborator_directory(
                options,
                true,
            )?;

            hire(
                &directory,
                &model,
                &organization,
                &role,
                profile,
            )
        }

        "list" => {
            let registry = open_registry(options)?;

            println!(
                "{}",
                serde_json::to_string_pretty(
                    &registry.list()?,
                ).map_err(io::Error::other)?,
            );

            Ok(())
        }

        "show" => {
            let registry = open_registry(options)?;

            let key = required_option(
                options,
                "--collaborator",
            )?;

            println!(
                "{}",
                serde_json::to_string_pretty(
                    &registry.show(&key)?,
                ).map_err(io::Error::other)?,
            );

            Ok(())
        }

        "notes" => {
            let directory = collaborator_directory(
                options,
                false,
            )?;

            let memory = WorkingMemory::load(&directory)?;

            let result = match optional_option(options, "--id") {
                Some(id) => memory.read(&id)?,
                None => memory.list(page_offset(options)?),
            };

            println!(
                "{}",
                serde_json::to_string_pretty(&result)
                    .map_err(io::Error::other)?,
            );

            Ok(())
        }

        "inbox" => {
            let registry = open_registry(options)?;

            let key = required_option(
                options,
                "--collaborator",
            )?;

            let directory = registry.directory(&key)?;

            if !directory.is_dir() {
                return Err(io::Error::other(
                    "Collaborator is not initialized",
                ));
            }

            let mailbox = Mailbox::open(&directory)?;

            let result = match optional_option(options, "--id") {
                Some(id) => mailbox.read(&id)?,
                None => mailbox.list(page_offset(options)?)?,
            };

            println!(
                "{}",
                serde_json::to_string_pretty(&result)
                    .map_err(io::Error::other)?,
            );

            Ok(())
        }

        "editorial-session" => {
            let model = required_option(options, "--model")?;
            let directory = collaborator_directory(
                options,
                false,
            )?;
            let repository = required_option(options, "--repository")?;
            let project = required_option(options, "--project-root")?;
            let project_root = Path::new(&project).canonicalize()?;
            let upstream = required_option(options, "--upstream")?;
            let fork = required_option(options, "--fork")?;
            let forge_name =
                required_option(options, "--forge")?;

            let identity =
                ForgeRegistry::open(&directory)?
                    .get(&forge_name)?;

            let account = identity.account().to_string();
            let forge = identity.configuration().clone();

            let target = ContributionTarget::new(
                project_root,
                Path::new(&repository).to_path_buf(),
                account,
                upstream.to_string(),
                fork.to_string(),
                Some(forge),
            )?;

            let collaborator_key = optional_option(
                options,
                "--collaborator",
            );

            let team = collaborator_key.as_ref()
                .map(|_| open_registry(options))
                .transpose()?;

            run_session(
                &directory,
                &model,
                &target,
                team.as_ref(),
                collaborator_key.as_deref(),
            )
        }
        "initialize-collaborator" => {
            let model = required_option(options, "--model")?;
            let directory = required_option(options, "--state-dir")?;

            initialize(Path::new(&directory), &model)
        }
        "--help" | "-h" => {
            println!("{}", usage());
            Ok(())
        }

        value => Err(invalid_input(format!(
            "Unknown Workforce command: {value}",
        ))),
    }
}

fn forge_configuration(
    options: &[String],
    provider_option: &str,
) -> io::Result<ForgeConfiguration> {
    let provider = optional_option(options, provider_option)
        .unwrap_or_else(|| "github".to_string());
    let kind = ForgeKind::parse(&provider)?;

    let base_url = optional_option(options, "--forge-url")
        .unwrap_or_else(|| match kind {
            ForgeKind::GitHub => "https://github.com".to_string(),
            ForgeKind::Gitea => String::new(),
        });

    if base_url.is_empty() {
        return Err(invalid_input("Gitea requires --forge-url"));
    }

    let authentication = if let Some(app_id_environment) =
        optional_option(options, "--forge-app-id-env")
    {
        if kind != ForgeKind::GitHub {
            return Err(invalid_input(
                "GitHub App authentication requires GitHub",
            ));
        }

        let private_key_environment = required_option(
            options,
            "--forge-private-key-env",
        )?;

        let installation_id = required_option(
            options,
            "--forge-installation-id",
        )?
        .parse::<u64>()
        .map_err(|_| invalid_input(
            "Invalid GitHub App installation id",
        ))?;

        ForgeAuthentication::GitHubApp {
            app_id_environment,
            private_key_environment,
            installation_id,
        }
    } else if let Some(variable) =
        optional_option(options, "--forge-token-env")
    {
        ForgeAuthentication::TokenEnvironment { variable }
    } else {
        ForgeAuthentication::GitHubCli
    };

    ForgeConfiguration::new(kind, &base_url, authentication)
}

fn has_option(options: &[String], name: &str) -> bool {
    options.iter().any(|value| value == name)
}

fn page_offset(options: &[String]) -> io::Result<usize> {
    optional_option(options, "--offset")
        .map(|value| {
            value.parse::<usize>()
                .map_err(|_| invalid_input("Invalid offset"))
        })
        .transpose()
        .map(|value| value.unwrap_or(0))
}

fn open_registry(options: &[String]) -> io::Result<Registry> {
    let root = match optional_option(options, "--root") {
        Some(value) => PathBuf::from(value),

        None => match env::var_os("BEZOTCORP_WORKFORCE_HOME") {
            Some(value) => PathBuf::from(value),

            None => home_directory()?
                .join(".bezotcorp")
                .join("workforce"),
        },
    };

    if root.as_os_str().is_empty() {
        return Err(invalid_input(
            "Empty Workforce root directory",
        ));
    }

    Registry::open(&root)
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
        _ => Err(io::Error::other(
            "Unable to locate the user home directory",
        )),
    }
}

fn collaborator_directory(
    options: &[String],
    register: bool,
) -> io::Result<PathBuf> {
    let directory = optional_option(options, "--state-dir");
    let key = optional_option(options, "--collaborator");

    match (directory, key) {
        (Some(directory), None) => {
            if directory.trim().is_empty() {
                return Err(invalid_input(
                    "Empty collaborator state directory",
                ));
            }

            Ok(PathBuf::from(directory))
        }

        (None, Some(key)) => {
            let registry = open_registry(options)?;

            if register {
                registry.register(&key)?;
            }

            registry.directory(&key)
        }

        (Some(_), Some(_)) => Err(invalid_input(
            "Choose either --state-dir or --collaborator",
        )),

        (None, None) => Err(invalid_input(
            "Missing --collaborator or --state-dir",
        )),
    }
}

fn required_option(options: &[String], name: &str) -> io::Result<String> {
    optional_option(options, name)
        .ok_or_else(|| invalid_input(format!("missing required option {name}")))
}

fn optional_option(options: &[String], name: &str) -> Option<String> {
    options
        .iter()
        .position(|value| value == name)
        .and_then(|index| options.get(index + 1))
        .cloned()
}

fn usage() -> &'static str {
    "bezotcorp_workforce work --team <key,key> --model <model> [--interval <seconds>]\n\
bezotcorp_workforce tools --collaborator <key> [--grant <tool> | --revoke <tool> | --decline <tool>]\n\
bezotcorp_workforce forges --collaborator <key> [--name <name>] [--remove]\n\
bezotcorp_workforce forges --collaborator <key> --name <name> --provider <github|gitea> --account <name> [forge authentication options]\n\
bezotcorp_workforce tasks --collaborator <key> [--id <id>] [--offset <n>]\n\
bezotcorp_workforce hire --collaborator <key> --organization <name> --role <role> --profile <profile> --model <name>\n\
bezotcorp_workforce list\n\
bezotcorp_workforce notes --collaborator <key> [--id <id>] [--offset <n>]\n\
bezotcorp_workforce inbox --collaborator <key> [--id <id>] [--offset <n>]\n\
bezotcorp_workforce show --collaborator <key>\n\
bezotcorp_workforce initialize-collaborator --model <name> --state-dir <path>\n\
bezotcorp_workforce editorial-session --model <name> --collaborator <key> --project-root <path> --repository <path> --upstream <owner/repo> --fork <owner/repo> --forge <configured-name>\n\
Forge configuration options: --provider <github|gitea> --forge-url <url> --forge-token-env <name>\n\
GitHub App options: --forge-app-id-env <name> --forge-private-key-env <name> --forge-installation-id <id>\n\
Optional registry directory: --root <path>"
}

fn usage_error() -> io::Error {
    invalid_input(usage())
}

fn invalid_input(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message.into())
}
