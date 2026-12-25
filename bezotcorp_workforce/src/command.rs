use std::{io, path::Path};

use serde_json::Value;

use crate::cli_options::CliOptions;
use crate::graph_configuration::GraphConfiguration;
use crate::collaborators::{
    AssignmentTransition, ContractRegistry, ContributionTarget,
    EditorialSession, ForgeIdentity, ForgeRegistry, Hiring, HumanResources,
    Mailbox, OrganizationRegistry, RoleProfile, Scheduler,
    TaskAdministration, ToolAdministration, WorkingMemory,
};
use crate::invalid_input::invalid_input;
use bezotcorp_common_graph::ContractStatus;
use bezotcorp_common_graph::TransactionType;

const USAGE: &str = "bezotcorp_workforce graph-administration --operation <create-service|create-position|create-responsibility|create-permission|attach-service|attach-position|attach-responsibility|attach-permission|assign-position|assign-responsibility|assign-permission|revoke|suspend|restore|effective> [operation options]\n\
bezotcorp_workforce organizations [--id <uuid>] [--name <name>]\n\
bezotcorp_workforce organizations --create --name <name>\n\
bezotcorp_workforce initialize-graph\n\
bezotcorp_workforce work --team <key,key> --model <model> [--interval <seconds>]\n\
bezotcorp_workforce tools --collaborator <key> [--grant <tool> | --revoke <tool> | --decline <tool>]\n\
bezotcorp_workforce forges --collaborator <key> [--name <name>] [--remove]\n\
bezotcorp_workforce forges --collaborator <key> --name <name> --provider <github|gitea> --account <name> --git-email <email> --git-signing-key-env <name> [forge authentication options]\n\
bezotcorp_workforce tasks --collaborator <key> [--id <id>] [--offset <n>]\n\
bezotcorp_workforce hr --collaborator <key> [--id <id>] [--accept | --decline] [--response <text>] [--offset <n>]\n\
bezotcorp_workforce assign --collaborator <key> --organization <name> --role <role> --profile <profile>\n\
bezotcorp_workforce hire --collaborator <key> --organization <name> --role <role> --profile <profile> --model <name>\n\
bezotcorp_workforce contracts --collaborator <key> [--date <YYYY-MM-DD>] [--organization-id <id>]\n\
bezotcorp_workforce contracts --collaborator <key> --propose --organization-id <id> --starts-at <YYYY-MM-DD> [--ends-at <YYYY-MM-DD>] --terms <text>\n\
bezotcorp_workforce contracts --collaborator <key> --id <id> [--decision <accepted|refused|suspended|terminated> --reason <text>]\n\
bezotcorp_workforce list\n\
bezotcorp_workforce notes --collaborator <key> [--id <id>] [--offset <n>]\n\
bezotcorp_workforce inbox --collaborator <key> [--id <id>] [--offset <n>]\n\
bezotcorp_workforce show --collaborator <key>\n\
bezotcorp_workforce initialize-collaborator --model <name> --state-dir <path>\n\
bezotcorp_workforce editorial-session --model <name> --collaborator <key> --project-root <path> --repository <path> --upstream <owner/repo> --fork <owner/repo> --forge <configured-name>\n\
Forge configuration options: --provider <github|gitea> --forge-url <url> --forge-token-env <name>\n\
GitHub App options: --forge-app-id-env <name> --forge-private-key-env <name> --forge-installation-id <id>\n\
Optional registry directory: --root <path>";

pub(crate) enum Command {
    GraphAdministration,
    Organizations,
    Work,
    Contracts,
    Forges,
    Tools,
    Tasks,
    Hr,
    Assign,
    Hire,
    List,
    Show,
    Notes,
    Inbox,
    EditorialSession,
    InitializeCollaborator,
    InitializeGraph,
    Help,
}

impl Command {
    pub(crate) fn parse(value: &str) -> io::Result<Self> {
        match value {
            "graph-administration" => Ok(Self::GraphAdministration),
            "organizations" => Ok(Self::Organizations),
            "work" => Ok(Self::Work),
            "contracts" => Ok(Self::Contracts),
            "forges" => Ok(Self::Forges),
            "tools" => Ok(Self::Tools),
            "tasks" => Ok(Self::Tasks),
            "hr" => Ok(Self::Hr),
            "assign" => Ok(Self::Assign),
            "hire" => Ok(Self::Hire),
            "list" => Ok(Self::List),
            "show" => Ok(Self::Show),
            "notes" => Ok(Self::Notes),
            "inbox" => Ok(Self::Inbox),
            "editorial-session" => Ok(Self::EditorialSession),
            "initialize-collaborator" => Ok(Self::InitializeCollaborator),
            "initialize-graph" => Ok(Self::InitializeGraph),
            "--help" | "-h" => Ok(Self::Help),

            value => Err(invalid_input(
                format!("Unknown Workforce command: {value}",),
            )),
        }
    }

    pub(crate) fn usage_error() -> io::Error {
        invalid_input(USAGE)
    }

    pub(crate) fn run(self, options: &CliOptions) -> io::Result<()> {
        match self {
            Self::GraphAdministration => Self::print(&crate::graph_administration::GraphAdministration::run(options)?),
            Self::Organizations => Self::organizations(options),
            Self::Work => Self::work(options),
            Self::Contracts => Self::contracts(options),
            Self::Forges => Self::forges(options),
            Self::Tools => Self::tools(options),
            Self::Tasks => Self::tasks(options),
            Self::Hr => Self::hr(options),
            Self::Assign => Self::assign(options),
            Self::Hire => Self::hire(options),
            Self::List => Self::list(options),
            Self::Show => Self::show(options),
            Self::Notes => Self::notes(options),
            Self::Inbox => Self::inbox(options),
            Self::EditorialSession => Self::editorial_session(options),
            Self::InitializeCollaborator => Self::initialize_collaborator(options),
            Self::InitializeGraph => Self::initialize_graph(),
            Self::Help => {
                println!("{USAGE}");
                Ok(())
            }
        }
    }

    fn contracts(options: &CliOptions) -> io::Result<()> {
        let directory = options.collaborator_directory(false)?;

        let today = bezotcorp_site_common::today_yyyy_mm_dd();

        let propose = options.has("--propose");
        let decision = options.optional("--decision");
        let id = options.optional("--id");
        let organization = options.optional("--organization-id");

        if propose && (decision.is_some() || id.is_some()) {
            return Err(invalid_input(
                "Contract proposal cannot be combined with a decision or identifier",
            ));
        }

        if decision.is_some() && id.is_none() {
            return Err(invalid_input(
                "Contract decision requires --id",
            ));
        }

        if options.has("--decision") && decision.is_none() {
            return Err(invalid_input(
                "Missing contract decision",
            ));
        }

        if !propose && (id.is_some() || decision.is_some())
            && organization.is_some()
        {
            return Err(invalid_input(
                "Choose a contract identifier or an organization",
            ));
        }

        let result = if propose {
            let organization =
                options.required("--organization-id")?;

            let starts_at =
                options.required("--starts-at")?;

            let ends_at = options.optional("--ends-at");

            let terms = options.required("--terms")?;

            let collaborator_id = options.registry()?.collaborator_id(
                &options.required("--collaborator")?,
            )?;

            let id = ContractRegistry::propose(
                &directory,
                &organization,
                collaborator_id,
                &starts_at,
                ends_at.as_deref(),
                &terms,
                &today,
            )?;

            ContractRegistry::read(&directory, &id)?
        } else if let Some(id) = id {
            if let Some(decision) = decision {
                ContractRegistry::transition(
                    &directory,
                    &id,
                    ContractStatus::parse(&decision)?,
                    &today,
                    &options.required("--reason")?,
                )?;
            }

            ContractRegistry::read(&directory, &id)?
        } else {
            let date = options.optional("--date")
                .unwrap_or(today);

            if let Some(organization) = organization {
                serde_json::json!({
                    "organization_id": organization,
                    "date": date,
                    "effective_contracts":
                        ContractRegistry::effective_contracts(
                            &directory,
                            &organization,
                            &date,
                        )?,
                })
            } else {
                ContractRegistry::context(&directory, &date)?
            }
        };

        Self::print(&result)
    }

    fn organizations(options: &CliOptions) -> io::Result<()> {
        let configuration = GraphConfiguration::load()?;
        let runtime = tokio::runtime::Runtime::new()
            .map_err(io::Error::other)?;

        let create = options.has("--create");
        let id = options.optional("--id");
        let name = options.optional("--name");

        if (options.has("--id") && id.is_none())
            || (options.has("--name") && name.is_none())
        {
            return Err(invalid_input(
                "Missing organization option value",
            ));
        }

        let result = runtime.block_on(async {
            match (create, id, name) {
            (true, None, Some(name)) => {
                OrganizationRegistry::create(&configuration, &name).await
            }
            (false, Some(id), Some(name)) => {
                OrganizationRegistry::rename(&configuration, &id, &name).await
            }
            (false, Some(id), None) => {
                OrganizationRegistry::read(&configuration, &id).await
            }
            (false, None, None) => {
                OrganizationRegistry::list(&configuration).await
            }
            _ => {
                return Err(invalid_input(
                    "Invalid organization operation",
                ));
            }
            }
        })?;

        Self::print(&result)
    }

    fn work(options: &CliOptions) -> io::Result<()> {
        let team = options.registry()?;
        let model = options.required("--model")?;

        let keys = options
            .required("--team")?
            .split(',')
            .map(|value| value.trim().to_owned())
            .collect::<Vec<_>>();

        let interval = options
            .optional("--interval")
            .map(|value| value.parse::<u64>())
            .transpose()
            .map_err(io::Error::other)?
            .unwrap_or(0);

        Scheduler::new(&team, &model, &keys, interval)?.run()
    }

    fn forges(options: &CliOptions) -> io::Result<()> {
        let directory = options.collaborator_directory(false)?;

        let forges = ForgeRegistry::open(&directory)?;

        let result = match options.optional("--name") {
            None => forges.list()?,

            Some(name) if options.has("--remove") => {
                serde_json::json!({
                    "name": name,
                    "removed": forges.remove(&name)?,
                })
            }

            Some(name) if options.optional("--provider").is_some() => {
                let account = options.required("--account")?;
                let configuration = options.forge_configuration("--provider")?;

                let git_email = options.required("--git-email")?;

                let git_signing_key_environment = options.required("--git-signing-key-env")?;

                forges.set(
                    &name,
                    ForgeIdentity::new(
                        &account,
                        &git_email,
                        &git_signing_key_environment,
                        configuration,
                    )?,
                )?;

                serde_json::json!({
                    "name": name,
                    "configured": true,
                })
            }

            Some(name) => serde_json::to_value(forges.get(&name)?).map_err(io::Error::other)?,
        };

        Self::print(&result)?;

        Ok(())
    }

    fn tools(options: &CliOptions) -> io::Result<()> {
        let team = options.registry()?;
        let key = options.required("--collaborator")?;

        let administration = ToolAdministration::new(&team);

        let result = if let Some(name) = options.optional("--grant") {
            administration.grant(&key, &name)?
        } else if let Some(name) = options.optional("--revoke") {
            administration.revoke(&key, &name)?
        } else if let Some(name) = options.optional("--decline") {
            administration.decline(&key, &name)?
        } else {
            administration.describe(&key)?
        };

        Self::print(&result)?;

        Ok(())
    }

    fn tasks(options: &CliOptions) -> io::Result<()> {
        let team = options.registry()?;

        let key = options.required("--collaborator")?;

        team.directory(&key)?;

        let action = match options.optional("--id") {
            Some(id) => serde_json::json!({
                "type": "read_task",
                "id": id,
            }),

            None => serde_json::json!({
                "type": "list_tasks",
                "offset": options.page_offset()?,
            }),
        };

        println!("{}", TaskAdministration::new(&team).execute(&key, &action)?);

        Ok(())
    }

    fn hr(options: &CliOptions) -> io::Result<()> {
        let directory =
            options.collaborator_directory(false)?;

        let human_resources =
            HumanResources::open(&directory)?;

        let result = match options.optional("--id") {
            Some(id) if options.has("--accept") => {
                human_resources.resolve(
                    &id,
                    "accepted",
                    &options.required("--response")?,
                )?
            }

            Some(id) if options.has("--decline") => {
                human_resources.resolve(
                    &id,
                    "declined",
                    &options.required("--response")?,
                )?
            }

            Some(id) => human_resources.read(&id)?,

            None => {
                human_resources.list(options.page_offset()?)?
            }
        };

        Self::print(&result)?;

        Ok(())
    }

    fn assign(options: &CliOptions) -> io::Result<()> {
        let team = options.registry()?;
        let key = options.required("--collaborator")?;
        let organization =
            options.required("--organization")?;
        let role = options.required("--role")?;

        let profile = RoleProfile::parse(
            &options.required("--profile")?,
        )?;

        let result = AssignmentTransition::change(
            &team.directory(&key)?,
            &key,
            &organization,
            &role,
            profile,
        )?;

        Self::print(&result)?;

        Ok(())
    }

    fn hire(options: &CliOptions) -> io::Result<()> {
        let model = options.required("--model")?;
        let organization = options.required("--organization")?;
        let role = options.required("--role")?;
        let profile = RoleProfile::parse(
            &options.required("--profile")?,
        )?;

        if organization.trim().is_empty() || role.trim().is_empty() || model.trim().is_empty() {
            return Err(invalid_input("Missing hiring information"));
        }

        let directory = options.collaborator_directory(true)?;

        if let Some(key) = options.optional("--collaborator") {
            let collaborator = options.registry()?.show(&key)?;

            if collaborator["kind"] != "artificial_intelligence" {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "Artificial recruitment requires an artificial collaborator",
                ));
            }
        }

        Hiring::new(&directory, &model, &organization, &role, profile).run()
    }

    fn list(options: &CliOptions) -> io::Result<()> {
        let registry = options.registry()?;

        Self::print(&registry.list()?)?;

        Ok(())
    }

    fn show(options: &CliOptions) -> io::Result<()> {
        let registry = options.registry()?;

        let key = options.required("--collaborator")?;

        Self::print(&registry.show(&key)?)?;

        Ok(())
    }

    fn notes(options: &CliOptions) -> io::Result<()> {
        let directory = options.collaborator_directory(false)?;

        let memory = WorkingMemory::load(&directory)?;

        let result = match options.optional("--id") {
            Some(id) => memory.read(&id)?,
            None => memory.list(options.page_offset()?),
        };

        Self::print(&result)?;

        Ok(())
    }

    fn inbox(options: &CliOptions) -> io::Result<()> {
        let registry = options.registry()?;

        let key = options.required("--collaborator")?;

        let directory = registry.directory(&key)?;

        if !directory.is_dir() {
            return Err(io::Error::other("Collaborator is not initialized"));
        }

        let mailbox = Mailbox::open(&directory)?;

        let result = match options.optional("--id") {
            Some(id) => mailbox.read(&id)?,
            None => mailbox.list(options.page_offset()?)?,
        };

        Self::print(&result)?;

        Ok(())
    }

    fn editorial_session(options: &CliOptions) -> io::Result<()> {
        let model = options.required("--model")?;
        let directory = options.collaborator_directory(false)?;
        let repository = options.required("--repository")?;
        let project = options.required("--project-root")?;
        let project_root = Path::new(&project).canonicalize()?;
        let upstream = options.required("--upstream")?;
        let fork = options.required("--fork")?;
        let forge_name = options.required("--forge")?;

        let identity = ForgeRegistry::open(&directory)?.get(&forge_name)?;

        let account = identity.account().to_string();

        let git_email = identity.git_email()?.to_string();

        let git_signing_key_environment = identity.git_signing_key_environment()?.to_string();

        let forge = identity.configuration().clone();

        let target = ContributionTarget::new(
            project_root,
            Path::new(&repository).to_path_buf(),
            account,
            git_email,
            git_signing_key_environment,
            upstream.to_string(),
            fork.to_string(),
            forge,
        );

        let collaborator_key = options.optional("--collaborator");

        let team = collaborator_key
            .as_ref()
            .map(|_| options.registry())
            .transpose()?;

        EditorialSession::new(
            &directory,
            &model,
            &target,
            team.as_ref(),
            collaborator_key.as_deref(),
        )
        .run()
    }

    fn initialize_graph() -> io::Result<()> {
        let runtime = tokio::runtime::Runtime::new()
            .map_err(io::Error::other)?;

        let configuration = GraphConfiguration::load()?;

        runtime.block_on(async {
            let connection = configuration.connect().await?;

            let transaction = connection.transaction(
                configuration.database(),
                TransactionType::Schema,
            )
            .await
            .map_err(|error| io::Error::other(error.to_string()))?;

            transaction.execute(bezotcorp_common_graph::SCHEMA)
                .await
                .map_err(|error| io::Error::other(error.to_string()))?;

            transaction.commit().await
                .map_err(|error| io::Error::other(error.to_string()))
        })?;

        println!("Workforce graph schema applied");
        Ok(())
    }

    fn initialize_collaborator(options: &CliOptions) -> io::Result<()> {
        let model = options.required("--model")?;
        let directory = options.required("--state-dir")?;

        Hiring::editor_in_chief(Path::new(&directory), &model).run()
    }

    fn print(value: &Value) -> io::Result<()> {
        println!(
            "{}",
            serde_json::to_string_pretty(value).map_err(io::Error::other)?,
        );

        Ok(())
    }
}
