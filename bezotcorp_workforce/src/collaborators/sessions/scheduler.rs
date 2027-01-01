use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use bezotcorp_common_graph::{AuthorizationOperations, HierarchyOperations, NodeId};
use bezotcorp_site_common::Timestamp;
use serde_json::{Value, json};

use crate::administration::Administration;
use crate::collaborators::sessions::empty_environment::EmptyEnvironment;
use crate::collaborators::sessions::engine::Engine;
use crate::collaborators::sessions::private_attention::PrivateAttention;
use crate::collaborators::{
    Attention, AttentionListener, DirectoryLock, EditorialSession, HumanResources, Identity,
    IndividualSession, Mailbox, Persona, PersonalEnvironment, ProfessionalContext, Registry,
    SessionAuthority, TaskAdministration,
};
use crate::direct_contact::Client;
use crate::editorial_target_configuration::EditorialTargetConfiguration;
use crate::tools::ToolCatalog;

const FAILURE_RETRY_DELAY: Duration = Duration::from_secs(30);
const NOTIFICATION_RECOVERY_DELAY: Duration = Duration::from_secs(30);
const AUTHORITY_RESCAN_DELAY: Duration = Duration::from_secs(30);

pub(crate) struct Scheduler<'a> {
    team: &'a Registry,
    model: &'a str,
    keys: &'a [String],
    interval: u64,
    organization: NodeId,
    editorial_targets: Option<&'a BTreeMap<String, EditorialTargetConfiguration>>,
}

impl<'a> Scheduler<'a> {
    pub(crate) fn new(
        team: &'a Registry,
        model: &'a str,
        keys: &'a [String],
        interval: u64,
        organization: NodeId,
    ) -> io::Result<Self> {
        if keys.is_empty()
            || model.trim().is_empty()
            || (interval != 0 && interval < 60)
            || Instant::now()
                .checked_add(Duration::from_secs(interval))
                .is_none()
        {
            return Err(io::Error::other(
                "Provide model, collaborators and interval >= 60 or 0",
            ));
        }

        if keys.iter().collect::<BTreeSet<_>>().len() != keys.len() {
            return Err(io::Error::other("Duplicate scheduler worker"));
        }

        Ok(Self {
            team,
            model,
            keys,
            interval,
            organization,
            editorial_targets: None,
        })
    }

    pub(crate) fn with_editorial_targets(
        mut self,
        targets: &'a BTreeMap<String, EditorialTargetConfiguration>,
    ) -> Self {
        self.editorial_targets = Some(targets);
        self
    }

    pub(crate) fn run(&self) -> io::Result<()> {
        let directory = Registry::partition(self.team.root(), self.organization)?.join("scheduler");
        fs::create_dir_all(&directory)?;

        let _worker = DirectoryLock::session(&directory)?;
        let listener = AttentionListener::open(&directory)?;

        let workers = self.workers();

        self.recover_notifications(&workers);

        if self.interval == 0 {
            let private = PrivateAttention::poll(self.team, self.model, self.keys);
            let professional = self.run_round(&workers);
            private.and(professional)
        } else {
            self.run_periodically(workers, &listener)
        }
    }

    /// Resolve independently so a missing collaborator or an unavailable
    /// graph at startup cannot prevent all other workers from running.
    fn workers(&self) -> BTreeMap<&'a str, (PathBuf, PathBuf)> {
        let mut workers = BTreeMap::new();

        for key in self.keys {
            match self.worker_paths(key) {
                Ok(paths) => {
                    workers.insert(key.as_str(), paths);
                }
                Err(error) => eprintln!("{key}: {error}"),
            }
        }

        workers
    }

    fn worker_paths(&self, key: &str) -> io::Result<(PathBuf, PathBuf)> {
        Ok((
            self.team.worker_directory(key)?,
            self.team.professional_directory(key, self.organization)?,
        ))
    }

    fn run_round(&self, workers: &BTreeMap<&str, (PathBuf, PathBuf)>) -> io::Result<()> {
        let mut failed = workers.len() != self.keys.len();

        for key in self.keys {
            let Some((directory, professional)) = workers.get(key.as_str()) else {
                continue;
            };
            match self.visit_and_acknowledge(key, directory, professional) {
                Ok(()) => {}
                Err(error) => {
                    failed = true;
                    eprintln!("{key}: {error}");
                }
            }
        }

        if failed {
            Err(io::Error::other("Incomplete round"))
        } else {
            Ok(())
        }
    }

    fn run_periodically(
        &self,
        mut workers: BTreeMap<&'a str, (PathBuf, PathBuf)>,
        listener: &AttentionListener,
    ) -> io::Result<()> {
        let period = Duration::from_secs(self.interval);
        let now = Instant::now();

        let mut next_periodic = self
            .keys
            .iter()
            .map(|key| (key.clone(), now))
            .collect::<BTreeMap<_, _>>();

        let mut retry_after = next_periodic.clone();
        let mut next_recovery = now + NOTIFICATION_RECOVERY_DELAY;
        let mut next_private_scan = now;
        let mut next_authority_scan = now;
        let mut access_stamps: Option<BTreeMap<String, Value>> = None;

        loop {
            let now = Instant::now();

            if now >= next_recovery {
                self.recover_notifications(&workers);
                next_recovery = now + NOTIFICATION_RECOVERY_DELAY;
            }

            if now >= next_private_scan {
                if let Err(error) = PrivateAttention::poll(self.team, self.model, self.keys) {
                    eprintln!("{error}");
                }
                next_private_scan = Instant::now() + NOTIFICATION_RECOVERY_DELAY;
            }

            if now >= next_authority_scan {
                match self.access_stamps() {
                    Ok(current) => {
                        if let Some(previous) = &access_stamps {
                            for key in self.keys {
                                if previous.get(key) != current.get(key) {
                                    next_periodic.insert(key.clone(), now);
                                }
                            }
                        } else {
                            // A first successful scan after graph unavailability
                            // also wakes workers that were previously skipped.
                            for key in self.keys {
                                next_periodic.insert(key.clone(), now);
                            }
                        }
                        access_stamps = Some(current);
                    }
                    Err(error) => {
                        eprintln!("scheduler authority scan: {error}");
                    }
                }
                next_authority_scan = Instant::now() + AUTHORITY_RESCAN_DELAY;
            }

            let mut ran = false;

            for key in self.keys {
                if now < retry_after[key] {
                    continue;
                }
                if !workers.contains_key(key.as_str()) {
                    match self.worker_paths(key) {
                        Ok(paths) => {
                            workers.insert(key.as_str(), paths);
                        }
                        Err(error) => {
                            eprintln!("{key}: {error}");
                            retry_after.insert(key.clone(), Instant::now() + FAILURE_RETRY_DELAY);
                            continue;
                        }
                    }
                }
                let (directory, professional) = &workers[key.as_str()];
                let due = now >= next_periodic[key];
                let pending = match Attention::has_pending(professional) {
                    Ok(pending) => pending,
                    Err(error) => {
                        eprintln!("{key}: attention: {error}");
                        true
                    }
                };

                if !due && !pending {
                    continue;
                }

                ran = true;
                match self.visit_and_acknowledge(key, directory, professional) {
                    Ok(()) => {
                        let next = Instant::now().checked_add(period).ok_or_else(|| {
                            io::Error::other("Scheduler interval exceeds clock range")
                        })?;
                        next_periodic.insert(key.clone(), next);
                        retry_after.insert(key.clone(), Instant::now());
                    }

                    Err(error) => {
                        eprintln!("{key}: {error}");

                        retry_after.insert(key.clone(), Instant::now() + FAILURE_RETRY_DELAY);
                    }
                }
            }

            if ran {
                continue;
            }

            let now = Instant::now();
            let mut wait = period
                .min(next_recovery.saturating_duration_since(now))
                .min(next_authority_scan.saturating_duration_since(now))
                .min(next_private_scan.saturating_duration_since(now));

            for key in self.keys {
                let ready_at = match workers.get(key.as_str()) {
                    None => retry_after[key],
                    Some((_, professional))
                        if Attention::has_pending(professional).unwrap_or(true) =>
                    {
                        retry_after[key]
                    }
                    Some(_) => next_periodic[key].max(retry_after[key]),
                };
                wait = wait.min(ready_at.saturating_duration_since(now));
            }

            listener.wait(wait)?;
        }
    }

    /// Detects effective organizational changes, including those taking
    /// effect without a writer being present (expiry or a future assignment).
    /// A stamp is only a wake-up signal, never an authorization cache.
    fn access_stamps(&self) -> io::Result<BTreeMap<String, Value>> {
        let (accesses, mut reporting) = self.team.graph()?.read(async |transaction| {
            let date = Administration::today()?;
            let accesses = AuthorizationOperations::new(transaction)
                .resolve(Some(self.organization), None, &date, Timestamp::now())
                .await?;
            let reporting = HierarchyOperations::new(transaction)
                .reporting(self.organization, None, &date)
                .await?;
            Ok((accesses, reporting))
        })?;

        let mut stamps = BTreeMap::new();

        for access in accesses {
            if !self.keys.iter().any(|key| key == access.collaborator()) {
                continue;
            }

            // Query order is unspecified; compare a canonical set of sources.
            let sources = access
                .justifications()
                .iter()
                .map(serde_json::to_string)
                .collect::<Result<BTreeSet<_>, _>>()?;

            stamps.insert(
                access.collaborator().to_string(),
                json!([
                    ProfessionalContext::from_access(&access).with_reporting(
                        reporting
                            .remove(&access.collaborator_id())
                            .unwrap_or_default()
                    ),
                    sources
                ]),
            );
        }

        Ok(stamps)
    }

    /// Announces what an interrupted administrative operation left. The
    /// scheduler goes on without it, and tries again later.
    fn recover_notifications(&self, workers: &BTreeMap<&str, (PathBuf, PathBuf)>) {
        if let Err(error) = Administration::recover_notifications(self.team) {
            eprintln!("administrative notifications: {error}");
        }
        if let Err(error) =
            TaskAdministration::new(self.team, self.organization).recover_notifications()
        {
            eprintln!("task notifications: {error}");
        }
        for (key, (_, professional)) in workers {
            if let Err(error) =
                Mailbox::open(professional).and_then(|mailbox| mailbox.recover_notifications())
            {
                eprintln!("{key}: mailbox recovery: {error}");
            }
            if let Err(error) =
                HumanResources::open(professional).and_then(|hr| hr.recover_notifications())
            {
                eprintln!("{key}: HR recovery: {error}");
            }
        }
    }

    fn visit_and_acknowledge(
        &self,
        key: &str,
        directory: &Path,
        professional: &Path,
    ) -> io::Result<()> {
        let checkpoint = Attention::checkpoint(professional)?;
        self.visit(key, directory, professional)?;
        Attention::acknowledge_through(professional, checkpoint)
    }

    fn visit(&self, key: &str, directory: &Path, professional: &Path) -> io::Result<()> {
        if let Some(target) = self.editorial_targets.and_then(|targets| targets.get(key)) {
            return EditorialSession::new(
                directory,
                self.model,
                target,
                self.team,
                key,
                self.organization,
            )
            .run();
        }

        let lock = DirectoryLock::session(directory)?;

        Identity::load(directory)?.ok_or_else(|| io::Error::other("Missing identity"))?;

        let persona =
            Persona::load(directory)?.ok_or_else(|| io::Error::other("Missing persona"))?;

        let persona = persona.prompt()?;

        let authority = SessionAuthority::open(
            self.team,
            key,
            directory,
            professional,
            self.organization,
            ToolCatalog::merge([
                ToolCatalog::personal(),
                ToolCatalog::communication(),
                ToolCatalog::web(),
            ]),
        )?;

        let (access, _, tools) = authority.current()?;
        if !access.is_member() || tools.is_empty() {
            let client = Client::optional(self.team.root(), self.team.collaborator_id(key)?);
            return IndividualSession::run_locked(directory, self.model, client.as_ref(), false);
        }

        let mut environment =
            PersonalEnvironment::open(EmptyEnvironment, directory, professional, self.team, key)?;

        let result = Engine::new(self.model, &persona, directory, professional, &authority)
            .run(&mut environment);

        drop(lock);
        result
    }
}
