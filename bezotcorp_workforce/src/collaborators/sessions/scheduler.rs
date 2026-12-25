use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use bezotcorp_common_graph::NodeId;

use crate::administration::Administration;
use crate::collaborators::sessions::empty_environment::EmptyEnvironment;
use crate::collaborators::sessions::engine::Engine;
use crate::collaborators::{
    Attention, AttentionListener, DirectoryLock, Identity, Persona,
    PersonalEnvironment, Registry, SessionAuthority,
};
use crate::tools::ToolCatalog;

const FAILURE_RETRY_DELAY: Duration = Duration::from_secs(30);
const NOTIFICATION_RECOVERY_DELAY: Duration = Duration::from_secs(30);

pub(crate) struct Scheduler<'a> {
    team: &'a Registry,
    model: &'a str,
    keys: &'a [String],
    interval: u64,
    organization: NodeId,
}

impl<'a> Scheduler<'a> {
    pub(crate) fn new(
        team: &'a Registry,
        model: &'a str,
        keys: &'a [String],
        interval: u64,
        organization: NodeId,
    ) -> io::Result<Self> {
        if keys.is_empty() || model.trim().is_empty() || (interval != 0 && interval < 60) {
            return Err(io::Error::other(
                "Provide model, collaborators and interval >= 60 or 0",
            ));
        }

        Ok(Self {
            team,
            model,
            keys,
            interval,
            organization,
        })
    }

    pub(crate) fn run(&self) -> io::Result<()> {
        let directory = self.team.root().join("scheduler");
        fs::create_dir_all(&directory)?;

        let _worker = DirectoryLock::session(&directory)?;
        let listener = AttentionListener::open(self.team.root())?;

        let workers = self.workers()?;

        self.recover_notifications();

        if self.interval == 0 {
            self.run_round(&workers)
        } else {
            self.run_periodically(&workers, &listener)
        }
    }

    /// Personal and professional directories. They never change: they are
    /// resolved once, so that an unavailable graph only fails the visits and
    /// not the scheduler.
    fn workers(&self) -> io::Result<BTreeMap<&'a str, (PathBuf, PathBuf)>> {
        let mut workers = BTreeMap::new();

        for key in self.keys {
            let directory = self.team.worker_directory(key)?;
            let professional = self.team.professional_directory(key, self.organization)?;

            if workers
                .insert(key.as_str(), (directory, professional))
                .is_some()
            {
                return Err(io::Error::other(format!("Duplicate worker: {key}")));
            }
        }

        Ok(workers)
    }

    fn run_round(&self, workers: &BTreeMap<&str, (PathBuf, PathBuf)>) -> io::Result<()> {
        let mut failed = false;

        for key in self.keys {
            let (directory, professional) = &workers[key.as_str()];
            let checkpoint = Attention::checkpoint(professional)?;

            match self.visit(key, directory, professional) {
                Ok(()) => {
                    Attention::acknowledge_through(professional, checkpoint)?;
                }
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
        workers: &BTreeMap<&str, (PathBuf, PathBuf)>,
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

        loop {
            let now = Instant::now();

            if now >= next_recovery {
                self.recover_notifications();
                next_recovery = now + NOTIFICATION_RECOVERY_DELAY;
            }

            let mut ran = false;

            for key in self.keys {
                let (directory, professional) = &workers[key.as_str()];
                let due = now >= next_periodic[key];
                let pending = Attention::has_pending(professional)?;

                if (!due && !pending) || now < retry_after[key] {
                    continue;
                }

                ran = true;
                let checkpoint = Attention::checkpoint(professional)?;

                match self.visit(key, directory, professional) {
                    Ok(()) => {
                        Attention::acknowledge_through(professional, checkpoint)?;

                        next_periodic.insert(key.clone(), Instant::now() + period);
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
            let mut wait = period.min(next_recovery.saturating_duration_since(now));

            for key in self.keys {
                let ready_at = next_periodic[key].max(retry_after[key]);
                wait = wait.min(ready_at.saturating_duration_since(now));
            }

            listener.wait(wait)?;
        }
    }

    /// Announces what an interrupted administrative operation left. The
    /// scheduler goes on without it, and tries again later.
    fn recover_notifications(&self) {
        if let Err(error) = Administration::recover_notifications(self.team) {
            eprintln!("administrative notifications: {error}");
        }
    }

    fn visit(&self, key: &str, directory: &Path, professional: &Path) -> io::Result<()> {
        let _lock = DirectoryLock::session(directory)?;

        Identity::load(directory)?
            .ok_or_else(|| io::Error::other("Missing identity"))?;

        let persona = Persona::load(directory)?
            .ok_or_else(|| io::Error::other("Missing persona"))?;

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

        let mut environment = PersonalEnvironment::open(
            EmptyEnvironment,
            directory,
            professional,
            self.team,
            key,
        )?;

        Engine::new(self.model, &persona, directory, professional, &authority)
            .run(&mut environment)
    }
}
