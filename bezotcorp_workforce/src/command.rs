use std::{io, path::Path};

use bezotcorp_common_graph::{CollaboratorKind, ContractStatus, EdgeId, NodeId};
use serde_json::Value;

use crate::cli_options::CliOptions;
use crate::collaborators::{
    AssignmentTransition, ContractRegistry, ContributionTarget, EditorialSession, ForgeIdentity,
    ForgeRegistry, Hiring, HumanResources, Mailbox, OrganizationRegistry, Scheduler,
    TaskAdministration, ToolAdministration, WorkingMemory,
};
use crate::graph_administration::GraphAdministration;
use crate::invalid_input::invalid_input;

const USAGE: &str = "bezotcorp_workforce initialize-graph\n\
bezotcorp_workforce register --collaborator <key> --kind <human|artificial_intelligence>\n\
bezotcorp_workforce organizations [--id <uuid>]\n\
bezotcorp_workforce organizations --create --name <name> [--administrator <key>]\n\
bezotcorp_workforce organizations --id <uuid> --administrator <key>\n\
bezotcorp_workforce organizations --organization-id <uuid> --name <name> <decision>\n\
bezotcorp_workforce graph-administration --operation <catalog|decisions> --organization-id <uuid>\n\
bezotcorp_workforce graph-administration --operation access --organization-id <uuid> --collaborator <key>\n\
bezotcorp_workforce graph-administration --operation install-catalog --organization-id <uuid> <decision>\n\
bezotcorp_workforce graph-administration --operation create-service --name <name> --kind <kind> --organization-id <uuid> <decision>\n\
bezotcorp_workforce graph-administration --operation create-position --service-id <uuid> --name <name> --organization-id <uuid> <decision>\n\
bezotcorp_workforce graph-administration --operation <create-responsibility|create-permission> --name <name> --organization-id <uuid> <decision>\n\
bezotcorp_workforce graph-administration --operation <attach-service|detach-service> --service-id <uuid> --organization-id <uuid> <decision>\n\
bezotcorp_workforce graph-administration --operation <attach-position|detach-position> --service-id <uuid> --position-id <uuid> --organization-id <uuid> <decision>\n\
bezotcorp_workforce graph-administration --operation <attach-responsibility|detach-responsibility> --position-id <uuid> --responsibility-id <uuid> --organization-id <uuid> <decision>\n\
bezotcorp_workforce graph-administration --operation <attach-permission|detach-permission> --responsibility-id <uuid> --permission-id <uuid> --organization-id <uuid> <decision>\n\
bezotcorp_workforce graph-administration --operation <assign-position|assign-responsibility|assign-permission> --collaborator <key> <--position-id|--responsibility-id|--permission-id> <uuid> [--starts-at <YYYY-MM-DD>] [--ends-at <YYYY-MM-DD>] --organization-id <uuid> <decision>\n\
bezotcorp_workforce graph-administration --operation <revoke|revoke-exclusion|restore> --collaborator <key> --id <uuid> --organization-id <uuid> <decision>\n\
bezotcorp_workforce graph-administration --operation exclude-responsibility --collaborator <key> --id <position assignment> --responsibility-id <uuid> [--starts-at <YYYY-MM-DD>] [--ends-at <YYYY-MM-DD>] --organization-id <uuid> <decision>\n\
bezotcorp_workforce graph-administration --operation suspend --collaborator <key> [--permission-id <uuid>] --organization-id <uuid> <decision>\n\
bezotcorp_workforce tools --collaborator <key> --organization-id <uuid>\n\
bezotcorp_workforce tools --collaborator <key> --organization-id <uuid> <--grant|--revoke|--decline> <tool> <decision>\n\
bezotcorp_workforce assign --collaborator <key> --position-id <uuid> [--replace <assignment,assignment>] [--ends-at <YYYY-MM-DD>] --organization-id <uuid> <decision>\n\
bezotcorp_workforce hire --collaborator <key> --position-id <uuid> --model <name> [--starts-at <YYYY-MM-DD>] [--ends-at <YYYY-MM-DD>] --organization-id <uuid> <decision>\n\
bezotcorp_workforce initialize-collaborator --collaborator <key> --model <name> --organization-id <uuid> <decision>\n\
bezotcorp_workforce work --organization-id <uuid> --team <key,key> --model <model> [--interval <seconds>]\n\
bezotcorp_workforce editorial-session --organization-id <uuid> --model <name> --collaborator <key> --project-root <path> --repository <path> --upstream <owner/repo> --fork <owner/repo> --forge <configured-name>\n\
bezotcorp_workforce contracts --collaborator <key> [--date <YYYY-MM-DD>] [--organization-id <id>]\n\
bezotcorp_workforce contracts --collaborator <key> --propose --starts-at <YYYY-MM-DD> [--ends-at <YYYY-MM-DD>] --terms <text> --organization-id <uuid> <decision>\n\
bezotcorp_workforce contracts --collaborator <key> --id <id>\n\
bezotcorp_workforce contracts --collaborator <key> --id <id> --decision <accepted|refused|suspended|terminated> --organization-id <uuid> <decision>\n\
bezotcorp_workforce forges --collaborator <key> --organization-id <uuid> [--name <name>]\n\
bezotcorp_workforce forges --collaborator <key> --name <name> --remove --organization-id <uuid> <decision>\n\
bezotcorp_workforce forges --collaborator <key> --name <name> --provider <github|gitea> --account <name> --git-email <email> --git-signing-key-env <name> [forge authentication options] --organization-id <uuid> <decision>\n\
bezotcorp_workforce tasks --collaborator <key> --organization-id <uuid> [--id <id>] [--offset <n>]\n\
bezotcorp_workforce hr --collaborator <key> --organization-id <uuid> [--id <id>] [--offset <n>]\n\
bezotcorp_workforce hr --collaborator <key> --id <id> <--accept|--decline> --response <text> --organization-id <uuid> <decision>\n\
bezotcorp_workforce list\n\
bezotcorp_workforce show --collaborator <key>\n\
bezotcorp_workforce notes --collaborator <key> [--organization-id <uuid>] [--id <id>] [--offset <n>]\n\
bezotcorp_workforce inbox --collaborator <key> --organization-id <uuid> [--id <id>] [--offset <n>]\n\
<decision>: --actor <key of an administrator of the organization> --reason <text>\n\
Forge configuration options: --provider <github|gitea> --forge-url <url> --forge-token-env <name>\n\
GitHub App options: --forge-app-id-env <name> --forge-private-key-env <name> --forge-installation-id <id>\n\
Optional registry directory: --root <path>";

pub(crate) enum Command {
    GraphAdministration,
    Organizations,
    Register,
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
            "register" => Ok(Self::Register),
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
            Self::GraphAdministration => Self::print(&GraphAdministration::run(options)?),
            Self::Organizations => Self::organizations(options),
            Self::Register => Self::register(options),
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
            Self::InitializeGraph => Self::initialize_graph(options),
            Self::Help => {
                println!("{USAGE}");
                Ok(())
            }
        }
    }

    fn contracts(options: &CliOptions) -> io::Result<()> {
        let registry = options.registry()?;
        let collaborator = registry.collaborator_id(&options.required("--collaborator")?)?;
        let contracts = ContractRegistry::new(registry.graph()?, collaborator);

        let today = bezotcorp_site_common::today_yyyy_mm_dd();

        let propose = options.has("--propose");
        let decision = options.optional("--decision");
        let id = options.optional("--id");
        let organization = options.has("--organization-id");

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

        if !propose && id.is_some() && decision.is_none() && organization {
            return Err(invalid_input(
                "Choose a contract identifier or an organization",
            ));
        }

        let result = if propose {
            contracts.propose(
                &options.administration(&registry)?,
                &options.required("--starts-at")?,
                options.optional("--ends-at").as_deref(),
                &options.required("--terms")?,
                &today,
            )?
        } else if let Some(id) = id {
            match decision {
                Some(decision) => contracts.transition(
                    &options.administration(&registry)?,
                    &id,
                    ContractStatus::parse(&decision)?,
                    &today,
                )?,
                None => contracts.read(&id)?,
            }
        } else {
            let date = options.optional("--date").unwrap_or(today);

            if organization {
                let organization = options.organization()?;

                serde_json::json!({
                    "organization_id": organization,
                    "date": date,
                    "effective_contracts":
                        contracts.effective_contracts(organization, &date)?,
                })
            } else {
                contracts.context(&date)?
            }
        };

        Self::print(&result)
    }

    fn organizations(options: &CliOptions) -> io::Result<()> {
        let registry = options.registry()?;
        let organizations = OrganizationRegistry::new(registry.graph()?);

        let administrator = options
            .has("--administrator")
            .then(|| registry.collaborator_id(&options.required("--administrator")?))
            .transpose()?;

        let result = if options.has("--create") {
            organizations.create(&options.required("--name")?, administrator)?
        } else if options.has("--name") {
            organizations.rename(
                &options.administration(&registry)?,
                &options.required("--name")?,
            )?
        } else if let Some(administrator) = administrator {
            organizations.appoint(options.node("--id")?, administrator)?
        } else if options.has("--id") {
            organizations.read(options.node("--id")?)?
        } else {
            organizations.list()?
        };

        Self::print(&result)
    }

    fn register(options: &CliOptions) -> io::Result<()> {
        let kind: CollaboratorKind =
            serde_json::from_value(Value::String(options.required("--kind")?))
                .map_err(|_| invalid_input("Unknown collaborator kind"))?;
        let key = options.required("--collaborator")?;

        let id = options.registry()?.register_kind(&key, kind)?;

        Self::print(&serde_json::json!({
            "id": id,
            "key": key,
            "kind": kind,
        }))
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

        Scheduler::new(&team, &model, &keys, interval, options.organization()?)?.run()
    }

    fn forges(options: &CliOptions) -> io::Result<()> {
        let directory = options.professional_directory()?;

        let forges = ForgeRegistry::open(&directory)?;

        if options.has("--remove") || options.has("--provider") {
            options.administration(&options.registry()?)?.authorize()?;
        }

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

        let tools = ToolAdministration::new(&team);

        let result = if options.has("--grant") {
            tools.grant(
                &options.administration(&team)?,
                &key,
                &options.required("--grant")?,
            )?
        } else if options.has("--revoke") {
            tools.revoke(
                &options.administration(&team)?,
                &key,
                &options.required("--revoke")?,
            )?
        } else if options.has("--decline") {
            tools.decline(
                &options.administration(&team)?,
                &key,
                &options.required("--decline")?,
            )?
        } else {
            tools.describe(&key, options.organization()?)?
        };

        Self::print(&result)
    }

    fn tasks(options: &CliOptions) -> io::Result<()> {
        let team = options.registry()?;

        let key = options.required("--collaborator")?;

        let organization = options.organization()?;

        team.professional_directory(&key, organization)?;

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

        println!(
            "{}",
            TaskAdministration::new(&team, organization).execute(&key, &action)?,
        );

        Ok(())
    }

    fn hr(options: &CliOptions) -> io::Result<()> {
        let directory =
            options.professional_directory()?;

        let human_resources =
            HumanResources::open(&directory)?;

        let answer = |id: &str, status: &str| {
            let registry = options.registry()?;
            let administration = options.administration(&registry)?;

            administration.announce(
                &options.required("--collaborator")?,
                "human_resources",
                &format!("{id}:{status}"),
                || {
                    administration.authorize()?;
                    human_resources.resolve(id, status, &options.required("--response")?)
                },
            )
        };

        let result = match options.optional("--id") {
            Some(id) if options.has("--accept") => {
                answer(&id, "accepted")?
            }

            Some(id) if options.has("--decline") => {
                answer(&id, "declined")?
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

        let replaced = match options.optional("--replace") {
            Some(value) => value
                .split(',')
                .map(|id| EdgeId::parse(id.trim()))
                .collect::<io::Result<Vec<_>>>()?,
            None => Vec::new(),
        };

        let result = AssignmentTransition::change(
            &team,
            &options.administration(&team)?,
            &options.required("--collaborator")?,
            options.node("--position-id")?,
            &replaced,
            options.end_date()?,
        )?;

        Self::print(&result)
    }

    fn hire(options: &CliOptions) -> io::Result<()> {
        let team = options.registry()?;
        let position: NodeId = options.node("--position-id")?;

        let result = Hiring::new(
            &team,
            &options.administration(&team)?,
            &options.required("--collaborator")?,
            &options.required("--model")?,
        )?
        .run(position, options.start_date()?, options.end_date()?)?;

        Self::print(&result)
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
        // Without an organization, the personal notes.
        let directory = if options.has("--organization-id") {
            options.professional_directory()?
        } else {
            options.collaborator_directory()?
        };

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

        let directory = registry.professional_directory(&key, options.organization()?)?;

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
        let team = options.registry()?;
        let key = options.required("--collaborator")?;
        let directory = team.worker_directory(&key)?;
        let repository = options.required("--repository")?;
        let project = options.required("--project-root")?;
        let project_root = Path::new(&project).canonicalize()?;
        let upstream = options.required("--upstream")?;
        let fork = options.required("--fork")?;
        let forge_name = options.required("--forge")?;

        let identity = ForgeRegistry::open(
            &team.professional_directory(&key, options.organization()?)?,
        )?
        .get(&forge_name)?;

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

        EditorialSession::new(
            &directory,
            &model,
            &target,
            &team,
            &key,
            options.organization()?,
        )
        .run()
    }

    fn initialize_graph(options: &CliOptions) -> io::Result<()> {
        options.registry()?.graph()?.initialize()?;

        println!("Workforce graph schema applied");
        Ok(())
    }

    fn initialize_collaborator(options: &CliOptions) -> io::Result<()> {
        let team = options.registry()?;

        let result = Hiring::new(
            &team,
            &options.administration(&team)?,
            &options.required("--collaborator")?,
            &options.required("--model")?,
        )?
        .editor_in_chief()?;

        Self::print(&result)
    }

    fn print(value: &Value) -> io::Result<()> {
        println!(
            "{}",
            serde_json::to_string_pretty(value).map_err(io::Error::other)?,
        );

        Ok(())
    }
}
