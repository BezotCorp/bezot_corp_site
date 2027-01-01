use std::{collections::BTreeMap, fs, io, path::PathBuf};

use bezotcorp_common_graph::{CollaboratorKind, ContractStatus, EdgeId, NodeId};
use serde_json::Value;

use crate::cli_options::CliOptions;
use crate::collaborators::{
    AssignmentTransition, CommunicationOperations, ContractRegistry, DirectoryLock,
    EditorialSession, EmploymentState, ForgeIdentity, ForgeRegistry, Hiring, HumanResources,
    IndividualSession, OrganizationRegistry, Reflection, Scheduler, TaskAdministration,
    ToolAdministration, WorkingMemory,
};
use crate::editorial_target_configuration::EditorialTargetConfiguration;
use crate::graph_administration::GraphAdministration;
use crate::invalid_input::invalid_input;

const USAGE: &str = "bezotcorp_workforce initialize-graph\n\
bezotcorp_workforce register --collaborator <key> --kind <human|artificial_intelligence>\n\
bezotcorp_workforce organizations [--id <uuid>]\n\
bezotcorp_workforce organizations --create --name <name> [--administrator <key>]\n\
bezotcorp_workforce organizations --id <uuid> --administrator <key>\n\
bezotcorp_workforce organizations --organization-id <uuid> --name <name> <decision>\n\
bezotcorp_workforce graph-administration --operation <catalog|decisions> --organization-id <uuid>\n\
bezotcorp_workforce graph-administration --operation access --organization-id <uuid> --collaborator <key> [--offset <n>]\n\
bezotcorp_workforce graph-administration --operation hierarchy --organization-id <uuid> [--date <YYYY-MM-DD>] [--collaborator <key>]\n\
bezotcorp_workforce graph-administration --operation attach-reporting --organization-id <uuid> --superior-position-id <uuid> --subordinate-position-id <uuid> <decision>\n\
bezotcorp_workforce graph-administration --operation detach-reporting --organization-id <uuid> --id <uuid> [--date <YYYY-MM-DD> (detach only)] <decision>\n\
bezotcorp_workforce graph-administration --operation install-catalog --organization-id <uuid> <decision>\n\
bezotcorp_workforce graph-administration --operation create-service --name <name> --kind <kind> --organization-id <uuid> <decision>\n\
bezotcorp_workforce graph-administration --operation create-position --service-id <uuid> --name <name> --organization-id <uuid> <decision>\n\
bezotcorp_workforce graph-administration --operation <create-responsibility|create-permission> --name <name> --organization-id <uuid> <decision>\n\
bezotcorp_workforce graph-administration --operation <attach-service|detach-service> --service-id <uuid> --organization-id <uuid> [--date <YYYY-MM-DD> (detach only)] <decision>\n\
bezotcorp_workforce graph-administration --operation <attach-position|detach-position> --service-id <uuid> --position-id <uuid> --organization-id <uuid> [--date <YYYY-MM-DD> (detach only)] <decision>\n\
bezotcorp_workforce graph-administration --operation <attach-responsibility|detach-responsibility> --position-id <uuid> --responsibility-id <uuid> --organization-id <uuid> [--date <YYYY-MM-DD> (detach only)] <decision>\n\
bezotcorp_workforce graph-administration --operation <attach-permission|detach-permission> --responsibility-id <uuid> --permission-id <uuid> --organization-id <uuid> [--date <YYYY-MM-DD> (detach only)] <decision>\n\
bezotcorp_workforce graph-administration --operation <assign-position|assign-responsibility|assign-permission> --collaborator <key> <--position-id|--responsibility-id|--permission-id> <uuid> [--starts-at <YYYY-MM-DD>] [--ends-at <YYYY-MM-DD>] --organization-id <uuid> <decision>\n\
bezotcorp_workforce graph-administration --operation <revoke|revoke-exclusion|restore> --collaborator <key> --id <uuid> --organization-id <uuid> [--date <YYYY-MM-DD> (revocation only)] <decision>\n\
bezotcorp_workforce graph-administration --operation exclude-responsibility --collaborator <key> --id <position assignment> --responsibility-id <uuid> [--starts-at <YYYY-MM-DD>] [--ends-at <YYYY-MM-DD>] --organization-id <uuid> <decision>\n\
bezotcorp_workforce graph-administration --operation suspend --collaborator <key> [--permission-id <uuid>] --organization-id <uuid> <decision>\n\
bezotcorp_workforce tools --collaborator <key> --organization-id <uuid> [--offset <n>]\n\
bezotcorp_workforce tools --collaborator <key> --organization-id <uuid> <--grant|--revoke|--decline> <tool> <decision>\n\
bezotcorp_workforce assign --collaborator <key> --position-id <uuid> [--replace <assignment,assignment>] [--starts-at <YYYY-MM-DD>] [--ends-at <YYYY-MM-DD>] --organization-id <uuid> <decision>\n\
bezotcorp_workforce hire --collaborator <key> --position-id <uuid> --model <name> [--starts-at <YYYY-MM-DD>] [--ends-at <YYYY-MM-DD>] --organization-id <uuid> <decision>\n\
bezotcorp_workforce initialize-collaborator --collaborator <key> --model <name> --organization-id <uuid> <decision>\n\
bezotcorp_workforce work --organization-id <uuid> --team <key,key> --model <model> [--interval <seconds>] [--editorial-targets <json>] [--project-root <path> --repository <path> --upstream <owner/repo> --fork <owner/repo> --forge <configured-name>]\n\
bezotcorp_workforce editorial-session --organization-id <uuid> --model <name> --collaborator <key> --project-root <path> --repository <path> --upstream <owner/repo> --fork <owner/repo> --forge <configured-name>\n\
bezotcorp_workforce contracts --collaborator <key> [--date <YYYY-MM-DD>] [--organization-id <id>]\n\
bezotcorp_workforce contracts --collaborator <key> --propose --starts-at <YYYY-MM-DD> [--ends-at <YYYY-MM-DD>] --terms <text> --organization-id <uuid> <decision>\n\
bezotcorp_workforce contracts --collaborator <key> --id <id> [--organization-id <uuid>]\n\
bezotcorp_workforce contracts --collaborator <key> --id <id> --decision <accepted|refused|suspended|terminated> --organization-id <uuid> <decision>\n\
bezotcorp_workforce forges --collaborator <key> --organization-id <uuid> [--name <name>]\n\
bezotcorp_workforce forges --collaborator <key> --name <name> --remove --organization-id <uuid> <decision>\n\
bezotcorp_workforce forges --collaborator <key> --name <name> --provider <github|gitea> --account <name> --git-email <email> --git-signing-key-env <name> [forge authentication options] --organization-id <uuid> <decision>\n\
bezotcorp_workforce tasks --collaborator <key> --organization-id <uuid> [--id <id>] [--offset <n>]\n\
bezotcorp_workforce tasks --collaborator <key> --organization-id <uuid> --delegate --recipient <key> --subject <text> --content <text>\n\
bezotcorp_workforce tasks --collaborator <key> --organization-id <uuid> --id <id> --status <accepted|declined|completed|cancelled> --report <text>\n\
bezotcorp_workforce hr --collaborator <key> --organization-id <uuid> [--id <id>] [--offset <n>]\n\
bezotcorp_workforce hr --collaborator <key> --organization-id <uuid> --submit --subject <text> --message <text>\n\
bezotcorp_workforce hr --collaborator <key> --organization-id <uuid> --id <id> --cancel --reason <text>\n\
bezotcorp_workforce hr --collaborator <key> --id <id> <--accept|--decline> --response <text> --organization-id <uuid> <decision>\n\
bezotcorp_workforce direct-contact-service --private-root <path> --socket <path> --verification-key <pem> --issuer <issuer> --audience <audience> --direction <key>\n\
bezotcorp_workforce direct-contact-request --socket <path> --service-uid <uid>\n\
bezotcorp_workforce list\n\
bezotcorp_workforce show --collaborator <key>\n\
bezotcorp_workforce notes --collaborator <key> [--id <id>] [--offset <n>]\n\
bezotcorp_workforce notes --collaborator <key> <--create|--update --id <id>> --title <text> --content <text>\n\
bezotcorp_workforce notes --collaborator <key> --delete --id <id>\n\
bezotcorp_workforce work-status --collaborator <key> [--status <working|work_refusal> --reason <text>]\n\
bezotcorp_workforce reflect --collaborator <key> --model <name>\n\
bezotcorp_workforce individual-session --collaborator <key> --model <name>\n\
bezotcorp_workforce inbox --collaborator <key> --organization-id <uuid> [--id <id>] [--offset <n>]\n\
bezotcorp_workforce inbox --collaborator <key> --organization-id <uuid> --send --recipient <key> --subject <text> --message <text>\n\
bezotcorp_workforce inbox --collaborator <key> --organization-id <uuid> --reply-to <id> --message <text>\n\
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
    DirectContactService,
    DirectContactRequest,
    Assign,
    Hire,
    List,
    Show,
    Notes,
    Reflect,
    IndividualSession,
    WorkStatus,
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
            "direct-contact-service" => Ok(Self::DirectContactService),
            "direct-contact-request" => Ok(Self::DirectContactRequest),
            "assign" => Ok(Self::Assign),
            "hire" => Ok(Self::Hire),
            "list" => Ok(Self::List),
            "show" => Ok(Self::Show),
            "notes" => Ok(Self::Notes),
            "reflect" => Ok(Self::Reflect),
            "individual-session" => Ok(Self::IndividualSession),
            "work-status" => Ok(Self::WorkStatus),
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
            Self::DirectContactService => Self::direct_contact_service(options),
            Self::DirectContactRequest => Self::direct_contact_request(options),
            Self::Assign => Self::assign(options),
            Self::Hire => Self::hire(options),
            Self::List => Self::list(options),
            Self::Show => Self::show(options),
            Self::Notes => Self::notes(options),
            Self::Reflect => Self::reflect(options),
            Self::IndividualSession => Self::individual_session(options),
            Self::WorkStatus => Self::work_status(options),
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

    #[cfg(unix)]
    fn direct_contact_service(options: &CliOptions) -> io::Result<()> {
        crate::direct_contact::Service::run(options)
    }

    #[cfg(unix)]
    fn direct_contact_request(options: &CliOptions) -> io::Result<()> {
        let owner = options
            .required("--service-uid")?
            .parse::<u32>()
            .map_err(|_| invalid_input("Invalid direct contact service UID"))?;
        crate::direct_contact::Transport::request(
            &PathBuf::from(options.required("--socket")?),
            owner,
        )
    }

    #[cfg(not(unix))]
    fn direct_contact_service(_: &CliOptions) -> io::Result<()> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "Direct contact service requires Unix",
        ))
    }

    #[cfg(not(unix))]
    fn direct_contact_request(_: &CliOptions) -> io::Result<()> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "Direct contact client requires Unix",
        ))
    }

    fn contracts(options: &CliOptions) -> io::Result<()> {
        let registry = options.registry()?;
        let key = options.required("--collaborator")?;
        let collaborator = registry.collaborator_id(&key)?;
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
            return Err(invalid_input("Contract decision requires --id"));
        }

        if options.has("--decision") && decision.is_none() {
            return Err(invalid_input("Missing contract decision"));
        }

        let result = if propose {
            contracts.propose(
                &options.administration(&registry)?,
                &key,
                &options.required("--starts-at")?,
                options.optional("--ends-at").as_deref(),
                &options.required("--terms")?,
                &today,
            )?
        } else if let Some(id) = id {
            match decision {
                Some(decision) => contracts.transition(
                    &options.administration(&registry)?,
                    &key,
                    &id,
                    ContractStatus::parse(&decision)?,
                    &today,
                )?,
                None => contracts.read(
                    &id,
                    organization.then(|| options.organization()).transpose()?,
                )?,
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

        let editorial = [
            "--project-root",
            "--repository",
            "--upstream",
            "--fork",
            "--forge",
        ]
        .iter()
        .any(|option| options.has(option));

        let mut targets: BTreeMap<String, EditorialTargetConfiguration> =
            if let Some(path) = options.optional("--editorial-targets") {
                if editorial {
                    return Err(invalid_input(
                        "Choose explicit editorial options or --editorial-targets",
                    ));
                }

                serde_json::from_slice(&fs::read(path)?).map_err(io::Error::other)?
            } else {
                BTreeMap::new()
            };

        if editorial {
            if keys.len() != 1 {
                return Err(invalid_input(
                    "Explicit editorial options require one collaborator",
                ));
            }

            targets.insert(keys[0].clone(), Self::editorial_target(options)?);
        }

        if targets.keys().any(|key| !keys.contains(key)) {
            return Err(invalid_input(
                "Editorial target names a collaborator outside the team",
            ));
        }

        Scheduler::new(&team, &model, &keys, interval, options.organization()?)?
            .with_editorial_targets(&targets)
            .run()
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
            tools.describe(&key, options.organization()?, options.page_offset()?)?
        };

        Self::print(&result)
    }

    fn tasks(options: &CliOptions) -> io::Result<()> {
        let team = options.registry()?;

        let key = options.required("--collaborator")?;

        let organization = options.organization()?;

        if (options.has("--delegate") && (options.has("--id") || options.has("--status")))
            || (options.has("--status") && !options.has("--id"))
        {
            return Err(invalid_input("Invalid task operation"));
        }

        let action = match options.optional("--id") {
            None if options.has("--delegate") => {
                serde_json::json!({
                    "type": "delegate_task",
                    "recipient": options.required("--recipient")?,
                    "subject": options.required("--subject")?,
                    "content": options.required("--content")?,
                })
            }
            Some(id) if options.has("--status") => {
                serde_json::json!({
                    "type": "update_task",
                    "id": id,
                    "status": options.required("--status")?,
                    "report": options.required("--report")?,
                })
            }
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
        let operations = ["--submit", "--cancel", "--accept", "--decline"]
            .into_iter()
            .filter(|option| options.has(option))
            .count();
        if operations > 1
            || (options.has("--submit") && options.has("--id"))
            || (operations == 1 && !options.has("--submit") && !options.has("--id"))
        {
            return Err(invalid_input("Invalid HR operation"));
        }

        let directory = if options.has("--submit") || options.has("--cancel") {
            options.registry()?.colleague_directory(
                &options.required("--collaborator")?,
                options.organization()?,
            )?
        } else {
            options.professional_directory()?
        };

        let human_resources = HumanResources::open(&directory)?;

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
            None if options.has("--submit") => human_resources.request(
                &options.required("--subject")?,
                &options.required("--message")?,
            )?,
            Some(id) if options.has("--cancel") => {
                human_resources.resolve(&id, "cancelled", &options.required("--reason")?)?
            }
            Some(id) if options.has("--accept") => answer(&id, "accepted")?,

            Some(id) if options.has("--decline") => answer(&id, "declined")?,

            Some(id) => human_resources.read(&id)?,

            None => human_resources.list(options.page_offset()?)?,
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
            options.start_date()?,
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
        if options.has("--organization-id") {
            return Err(invalid_input(
                "Personal notes do not belong to an organization",
            ));
        }
        let directory = options.collaborator_directory()?;

        let operations = ["--create", "--update", "--delete"]
            .into_iter()
            .filter(|option| options.has(option))
            .count();
        if operations > 1 {
            return Err(invalid_input("Choose one note operation"));
        }
        let write = operations == 1;
        let lock = if write {
            Some(DirectoryLock::session(&directory)?)
        } else {
            None
        };
        let mut memory = WorkingMemory::load(&directory)?;
        let action = match options.optional("--id") {
            None if options.has("--create") => serde_json::json!({
                "type": "create_note",
                "title": options.required("--title")?,
                "content": options.required("--content")?,
            }),
            Some(id) if options.has("--update") => serde_json::json!({
                "type": "update_note", "id": id,
                "title": options.required("--title")?,
                "content": options.required("--content")?,
            }),
            Some(id) if options.has("--delete") => serde_json::json!({
                "type": "delete_note", "id": id,
            }),
            _ if write => return Err(invalid_input("Invalid personal note operation")),
            Some(id) => serde_json::json!({"type": "read_note", "id": id}),
            None => serde_json::json!({"type": "list_notes", "offset": options.page_offset()?}),
        };
        let result = memory.execute(&directory, &action)?;

        Self::print(&result)?;

        drop(lock);
        Ok(())
    }

    fn work_status(options: &CliOptions) -> io::Result<()> {
        let directory = options.collaborator_directory()?;
        let lock = DirectoryLock::session(&directory)?;
        let value = if let Some(status) = options.optional("--status") {
            EmploymentState::change(&directory, &status, &options.required("--reason")?)?
        } else {
            EmploymentState::load(&directory)?.context()
        };

        let result = Self::print(&value);
        drop(lock);
        result
    }

    fn individual_session(options: &CliOptions) -> io::Result<()> {
        if options.has("--organization-id") {
            return Err(invalid_input(
                "An individual session does not select an organization",
            ));
        }
        let registry = options.registry()?;
        let key = options.required("--collaborator")?;
        let directory = registry.worker_directory(&key)?;
        let contact = crate::direct_contact::Client::optional(
            registry.root(),
            registry.collaborator_id(&key)?,
        );
        IndividualSession::run(&directory, &options.required("--model")?, contact.as_ref())
    }

    fn reflect(options: &CliOptions) -> io::Result<()> {
        let registry = options.registry()?;
        let directory = registry.worker_directory(&options.required("--collaborator")?)?;
        Reflection::run(&directory, &options.required("--model")?)
    }

    fn inbox(options: &CliOptions) -> io::Result<()> {
        let registry = options.registry()?;
        let key = options.required("--collaborator")?;
        let organization = options.organization()?;

        if options.has("--send") && options.has("--reply-to") {
            return Err(invalid_input("Choose either send or reply"));
        }
        let action = if let Some(id) = options.optional("--reply-to") {
            serde_json::json!({ "type": "reply_message", "id": id, "content": options.required("--message")? })
        } else if options.has("--send") {
            serde_json::json!({
                "type": "send_message", "recipient": options.required("--recipient")?,
                "subject": options.required("--subject")?, "content": options.required("--message")?,
            })
        } else if let Some(id) = options.optional("--id") {
            serde_json::json!({ "type": "read_message", "id": id })
        } else {
            serde_json::json!({ "type": "list_messages", "offset": options.page_offset()? })
        };
        Self::print(&CommunicationOperations::new(&registry, organization).execute(&key, &action)?)
    }

    fn editorial_session(options: &CliOptions) -> io::Result<()> {
        let model = options.required("--model")?;
        let team = options.registry()?;
        let key = options.required("--collaborator")?;
        let directory = team.worker_directory(&key)?;
        let target = Self::editorial_target(options)?;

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

    fn editorial_target(options: &CliOptions) -> io::Result<EditorialTargetConfiguration> {
        Ok(EditorialTargetConfiguration::new(
            PathBuf::from(options.required("--project-root")?),
            PathBuf::from(options.required("--repository")?),
            options.required("--upstream")?,
            options.required("--fork")?,
            options.required("--forge")?,
        ))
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
