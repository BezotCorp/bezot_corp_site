use std::io;
use std::path::Path;

use serde_json::Value;

use crate::cli_options::CliOptions;
use crate::collaborators::{
    AssignmentTarget, Responsibility, ContractRegistry, ContractStatus, ContributionTarget, EditorialSession, ForgeIdentity, ForgeRegistry, Hiring,
    HumanResources, Mailbox, RoleProfile, Scheduler, ToolAdministration,
    WorkingMemory, TaskBoard,
};
use crate::collaborators::OrganizationRegistry;
use crate::invalid_input::invalid_input;
use crate::typedb_connection::Connection;

const USAGE: &str = "bezotcorp_workforce organizations [--id <uuid>] [--name <name>]\n\
bezotcorp_workforce organizations --create --name <name>\n\
bezotcorp_workforce sync-graph\n\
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
bezotcorp_workforce contract-assignments --collaborator <key> --contract-id <id>\n\
bezotcorp_workforce contract-assignments --collaborator <key> --contract-id <id> --position <profile> [--starts-at <YYYY-MM-DD>] [--ends-at <YYYY-MM-DD>]\n\
bezotcorp_workforce contract-assignments --collaborator <key> --contract-id <id> --responsibility <name> [--starts-at <YYYY-MM-DD>] [--ends-at <YYYY-MM-DD>]\n\
bezotcorp_workforce contract-assignments --collaborator <key> --contract-id <id> --revoke <assignment-id> --reason <text>\n\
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
    Organizations,
    Work,
    Contracts,
    ContractAssignments,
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
    SyncGraph,
    Help,
}

impl Command {
    pub(crate) fn parse(value: &str) -> io::Result<Self> {
        match value {
            "organizations" => Ok(Self::Organizations),
            "work" => Ok(Self::Work),
            "contracts" => Ok(Self::Contracts),
            "contract-assignments" => Ok(Self::ContractAssignments),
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
            "sync-graph" => Ok(Self::SyncGraph),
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
            Self::Organizations => Self::organizations(options),
            Self::Work => Self::work(options),
            Self::Contracts => Self::contracts(options),
            Self::ContractAssignments => {
                Self::contract_assignments(options)
            },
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
            Self::SyncGraph => Self::sync_graph(options),
            Self::Help => {
                println!("{USAGE}");
                Ok(())
            }
        }
    }

    fn contract_assignments(
        options: &CliOptions,
    ) -> io::Result<()> {
        let directory = options.collaborator_directory(false)?;
        let today = bezotcorp_site_common::today_yyyy_mm_dd();

        let contract_id = options.required("--contract-id")?;
        let position = options.optional("--position");
        let responsibility = options.optional("--responsibility");
        let revoke = options.optional("--revoke");

        let operations = usize::from(position.is_some())
            + usize::from(responsibility.is_some())
            + usize::from(revoke.is_some());

        if operations > 1 {
            return Err(invalid_input(
                "Choose one assignment operation",
            ));
        }

        let result = if let Some(id) = revoke {
            ContractRegistry::revoke_assignment(
                &directory,
                &contract_id,
                &id,
                &today,
                &options.required("--reason")?,
            )?;

            ContractRegistry::read(
                &directory,
                &contract_id,
            )?
        } else if operations == 1 {
            let target = match (position, responsibility) {
                (Some(profile), None) => {
                    AssignmentTarget::Position(
                        RoleProfile::parse(&profile)?,
                    )
                }

                (None, Some(responsibility)) => {
                    AssignmentTarget::Responsibility(
                        Responsibility::parse(&responsibility)?,
                    )
                }

                _ => {
                    return Err(invalid_input(
                        "Invalid assignment target",
                    ));
                }
            };

            let starts_at = options.optional("--starts-at")
                .unwrap_or_else(|| today.clone());

            let ends_at = options.optional("--ends-at");

            let id = ContractRegistry::assign(
                &directory,
                &contract_id,
                target,
                &starts_at,
                ends_at.as_deref(),
                &today,
            )?;

            serde_json::json!({
                "assignment_id": id,
                "contract": ContractRegistry::read(
                    &directory,
                    &contract_id,
                )?,
            })
        } else {
            ContractRegistry::read(
                &directory,
                &contract_id,
            )?
        };

        Self::print(&result)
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

            let id = ContractRegistry::propose(
                &directory,
                &organization,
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
                    "effective_permissions":
                        ContractRegistry::effective_permissions(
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
        let registry = options.registry()?;
        let root = registry.root();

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

        let result = match (create, id, name) {
            (true, None, Some(name)) => {
                OrganizationRegistry::create(root, &name)?
            }
            (false, Some(id), Some(name)) => {
                OrganizationRegistry::rename(root, &id, &name)?
            }
            (false, Some(id), None) => {
                OrganizationRegistry::read(root, &id)?
            }
            (false, None, None) => {
                OrganizationRegistry::list(root)?
            }
            _ => {
                return Err(invalid_input(
                    "Invalid organization operation",
                ));
            }
        };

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

        println!("{}", team.tasks(&key, &action)?);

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

        let result = team.change_assignment(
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

    fn sync_graph(options: &CliOptions) -> io::Result<()> {
        let registry = options.registry()?;
        let organizations = registry.list()?;
        let organizations = organizations["organizations"]
            .as_array()
            .ok_or_else(|| io::Error::other("Invalid organization registry"))?
            .clone();

        let collaborators = registry.list()?;
        let collaborators = collaborators["collaborators"]
            .as_array()
            .ok_or_else(|| io::Error::other("Invalid collaborator registry"))?
            .clone();

        let contract_sources = collaborators
            .iter()
            .map(|collaborator| {
                let key = collaborator["key"]
                    .as_str()
                    .ok_or_else(|| io::Error::other("Invalid collaborator key"))?;
                let id = collaborator["id"]
                    .as_str()
                    .ok_or_else(|| io::Error::other("Invalid collaborator identifier"))?;
                let contracts = ContractRegistry::all(
                    &registry.directory(key)?,
                )?;

                Ok::<_, io::Error>((id.to_owned(), contracts))
            })
            .collect::<io::Result<Vec<_>>>()?;

        let runtime = tokio::runtime::Runtime::new().map_err(io::Error::other)?;

        runtime.block_on(async {
            let connection = Connection::from_environment()
                .await
                .map_err(|error| io::Error::other(error.to_string()))?;

            let existing_tasks = connection
                .read_tasks()
                .await
                .map_err(|error| io::Error::other(error.to_string()))?;

            let existing_tasks = existing_tasks
                .into_iter()
                .filter_map(|value| serde_json::from_str::<Value>(&value).ok())
                .filter_map(|value| value["graph-id"].as_str().map(str::to_owned))
                .collect::<std::collections::BTreeSet<_>>();

            let collaborators_by_key = collaborators
                .iter()
                .filter_map(|collaborator| {
                    Some((
                        collaborator["key"].as_str()?.to_owned(),
                        collaborator["id"].as_str()?.to_owned(),
                    ))
                })
                .collect::<std::collections::BTreeMap<_, _>>();

            for collaborator in collaborators {
                let key = collaborator["key"]
                    .as_str()
                    .ok_or_else(|| io::Error::other("Invalid collaborator key"))?;
                let tasks = TaskBoard::load(&registry.directory(key)?)?.all();

                for task in tasks {
                    let id = task["id"]
                        .as_str()
                        .ok_or_else(|| io::Error::other("Invalid task identifier"))?;

                    if existing_tasks.contains(id) {
                        continue;
                    }

                    let sender_id = collaborators_by_key
                        .get(task["sender"].as_str().unwrap_or_default())
                        .ok_or_else(|| io::Error::other("Unknown task sender"))?;
                    let recipient_id = collaborators_by_key
                        .get(task["recipient"].as_str().unwrap_or_default())
                        .ok_or_else(|| io::Error::other("Unknown task recipient"))?;
                    let created_at = task["created"]
                        .as_str()
                        .ok_or_else(|| io::Error::other("Invalid task creation date"))?;

                    connection
                        .create_task(
                            id,
                            sender_id,
                            recipient_id,
                            task["subject"].as_str().unwrap_or_default(),
                            task["content"].as_str().unwrap_or_default(),
                            &format!("{created_at}T00:00:00Z"),
                        )
                        .await
                        .map_err(|error| io::Error::other(error.to_string()))?;

                    let status = task["status"].as_str().unwrap_or("pending");
                    if status != "pending" {
                        connection
                            .update_task(
                                id,
                                status,
                                task["report"].as_str().unwrap_or_default(),
                                task["updated"]
                                    .as_str()
                                    .unwrap_or(created_at),
                            )
                            .await
                            .map_err(|error| io::Error::other(error.to_string()))?;
                    }
                }
            }

            let existing_contracts = connection
                .read_contracts()
                .await
                .map_err(|error| io::Error::other(error.to_string()))?;

            let existing_contracts = existing_contracts
                .into_iter()
                .filter_map(|value| serde_json::from_str::<Value>(&value).ok())
                .filter_map(|value| {
                    value["graph-id"]
                        .as_str()
                        .map(str::to_owned)
                })
                .collect::<std::collections::BTreeSet<_>>();

            for (collaborator_id, contracts) in &contract_sources {
                let contracts = contracts
                    .as_array()
                    .ok_or_else(|| io::Error::other("Invalid contract registry"))?;

                for contract in contracts {
                    let id = contract["id"]
                        .as_str()
                        .ok_or_else(|| io::Error::other("Invalid contract identifier"))?;

                    if existing_contracts.contains(id) {
                        continue;
                    }

                    let organization_id = contract["organization_id"]
                        .as_str()
                        .ok_or_else(|| io::Error::other("Invalid contract organization"))?;
                    let starts_at = contract["starts_at"]
                        .as_str()
                        .ok_or_else(|| io::Error::other("Invalid contract start date"))?;
                    let ends_at = contract["ends_at"].as_str();
                    let terms = contract["terms"]
                        .as_str()
                        .ok_or_else(|| io::Error::other("Invalid contract terms"))?;
                    let created_at = contract["events"]
                        .as_array()
                        .and_then(|events| events.first())
                        .and_then(|event| event["date"].as_str())
                        .ok_or_else(|| io::Error::other("Invalid contract creation date"))?;

                    connection
                        .create_contract(
                            id,
                            organization_id,
                            collaborator_id,
                            starts_at,
                            ends_at,
                            terms,
                            created_at,
                        )
                        .await
                        .map_err(|error| io::Error::other(error.to_string()))?;

                    if let Some(events) = contract["events"].as_array() {
                        for (sequence, event) in events.iter().enumerate() {
                            let status = event["status"]
                                .as_str()
                                .ok_or_else(|| io::Error::other("Invalid contract decision status"))?;
                            let date = event["date"]
                                .as_str()
                                .ok_or_else(|| io::Error::other("Invalid contract decision date"))?;
                            let reason = event["reason"]
                                .as_str()
                                .ok_or_else(|| io::Error::other("Invalid contract decision reason"))?;

                            connection
                                .record_contract_decision(
                                    &format!("{id}:decision:{sequence}"),
                                    id,
                                    date,
                                    sequence as i64,
                                    status,
                                    reason,
                                )
                                .await
                                .map_err(|error| io::Error::other(error.to_string()))?;
                        }
                    }

                    if let Some(assignments) = contract["assignments"].as_array() {
                        for assignment in assignments {
                            let target = &assignment["target"];
                            let target_type = target["kind"]
                                .as_str()
                                .ok_or_else(|| io::Error::other("Invalid contract assignment target"))?;
                            let target_id = target["value"]
                                .as_str()
                                .ok_or_else(|| io::Error::other("Invalid contract assignment identifier"))?;
                            let starts_at = assignment["starts_at"]
                                .as_str()
                                .ok_or_else(|| io::Error::other("Invalid assignment start date"))?;
                            let attributed_at = assignment["attributed_at"]
                                .as_str()
                                .ok_or_else(|| io::Error::other("Invalid assignment attribution date"))?;

                            connection
                                .assign_contract_target(
                                    assignment["id"]
                                        .as_str()
                                        .ok_or_else(|| io::Error::other("Invalid assignment identifier"))?,
                                    id,
                                    target_type,
                                    target_id,
                                    starts_at,
                                    assignment["ends_at"].as_str(),
                                    attributed_at,
                                )
                                .await
                                .map_err(|error| io::Error::other(error.to_string()))?;
                        }
                    }
                }
            }

            let existing = connection
                .read_organizations()
                .await
                .map_err(|error| io::Error::other(error.to_string()))?;

            let existing = existing
                .into_iter()
                .filter_map(|value| serde_json::from_str::<Value>(&value).ok())
                .filter_map(|value| {
                    Some((
                        value["graph-id"].as_str()?.to_owned(),
                        value["display-name"].as_str()?.to_owned(),
                    ))
                })
                .collect::<std::collections::BTreeMap<_, _>>();

            let collaborators = options.registry()?.list()?;
            let collaborators = collaborators["collaborators"]
                .as_array()
                .ok_or_else(|| io::Error::other("Invalid collaborator registry"))?;

            let existing_collaborators = connection
                .read_collaborators()
                .await
                .map_err(|error| io::Error::other(error.to_string()))?;

            let existing_collaborators = existing_collaborators
                .into_iter()
                .filter_map(|value| serde_json::from_str::<Value>(&value).ok())
                .filter_map(|value| {
                    Some((
                        value["graph-id"].as_str()?.to_owned(),
                        value["collaborator-kind"].as_str()?.to_owned(),
                    ))
                })
                .collect::<std::collections::BTreeMap<_, _>>();

            for collaborator in collaborators {
                let id = collaborator["id"]
                    .as_str()
                    .ok_or_else(|| io::Error::other("Invalid collaborator identifier"))?;
                let kind = collaborator["kind"]
                    .as_str()
                    .ok_or_else(|| io::Error::other("Invalid collaborator kind"))?;

                if !existing_collaborators.contains_key(id) {
                    connection
                        .create_collaborator(id, kind, &bezotcorp_site_common::today_yyyy_mm_dd())
                        .await
                        .map_err(|error| io::Error::other(error.to_string()))?;
                }
            }

            for organization in organizations {
                let id = organization["id"]
                    .as_str()
                    .ok_or_else(|| io::Error::other("Invalid organization identifier"))?;
                let name = organization["name"]
                    .as_str()
                    .ok_or_else(|| io::Error::other("Invalid organization name"))?;
                let created_at = organization["created_at"]
                    .as_str()
                    .ok_or_else(|| io::Error::other("Invalid organization date"))?;

                match existing.get(id) {
                    Some(previous) if previous != name => {
                        connection
                            .rename_organization(id, name)
                            .await
                            .map_err(|error| io::Error::other(error.to_string()))?;
                    }

                    Some(_) => {}

                    None => {
                        connection
                            .create_organization(id, name, created_at)
                            .await
                            .map_err(|error| io::Error::other(error.to_string()))?;
                    }
                }
            }

            Ok::<_, io::Error>(())
        })?;

        println!("Workforce organizations and collaborators synchronized");
        Ok(())
    }

    fn initialize_graph() -> io::Result<()> {
        let runtime = tokio::runtime::Runtime::new().map_err(io::Error::other)?;

        runtime.block_on(async {
            let connection = Connection::from_environment()
                .await
                .map_err(|error| io::Error::other(error.to_string()))?;

            connection
                .initialize_schema()
                .await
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
