use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    time::{Duration, Instant},
};

use crate::collaborators::sessions::empty_environment::EmptyEnvironment;
use crate::collaborators::sessions::engine::Engine;
use crate::collaborators::{
    Attention, AttentionListener, DirectoryLock, Identity, Persona,
    PersonalEnvironment, Registry,
};
use crate::tools::ToolCatalog;

const FAILURE_RETRY_DELAY: Duration = Duration::from_secs(30);

pub(crate) struct Scheduler<'a> {
    team: &'a Registry,
    model: &'a str,
    keys: &'a [String],
    interval: u64,
}

impl<'a> Scheduler<'a> {
    pub(crate) fn new(
        team: &'a Registry,
        model: &'a str,
        keys: &'a [String],
        interval: u64,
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
        })
    }

    pub(crate) fn run(&self) -> io::Result<()> {
        let directory = self.team.root().join("scheduler");
        fs::create_dir_all(&directory)?;

        let _worker = DirectoryLock::session(&directory)?;
        let listener = AttentionListener::open(self.team.root())?;

        self.validate_workers()?;

        if self.interval == 0 {
            self.run_round()
        } else {
            self.run_periodically(&listener)
        }
    }

    fn validate_workers(&self) -> io::Result<()> {
        let mut seen = BTreeSet::new();

        for key in self.keys {
            let collaborator = self.team.show(key)?;

            if !seen.insert(key)
                || collaborator["status"] != "initialized"
                || collaborator["kind"] != "artificial_intelligence"
            {
                return Err(io::Error::other(format!(
                    "Invalid or duplicate worker: {key}",
                )));
            }
        }

        Ok(())
    }

    fn run_round(&self) -> io::Result<()> {
        let mut failed = false;

        for key in self.keys {
            let collaborator = self.team.directory(key)?;
            let checkpoint = Attention::checkpoint(&collaborator)?;

            match self.visit(key) {
                Ok(()) => {
                    Attention::acknowledge_through(&collaborator, checkpoint)?;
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

    fn run_periodically(&self, listener: &AttentionListener) -> io::Result<()> {
        let period = Duration::from_secs(self.interval);
        let now = Instant::now();

        let mut next_periodic = self
            .keys
            .iter()
            .map(|key| (key.clone(), now))
            .collect::<BTreeMap<_, _>>();

        let mut retry_after = next_periodic.clone();

        loop {
            let now = Instant::now();
            let mut ran = false;

            for key in self.keys {
                let collaborator = self.team.directory(key)?;
                let due = now >= next_periodic[key];
                let pending = Attention::has_pending(&collaborator)?;

                if (!due && !pending) || now < retry_after[key] {
                    continue;
                }

                ran = true;
                let checkpoint = Attention::checkpoint(&collaborator)?;

                match self.visit(key) {
                    Ok(()) => {
                        Attention::acknowledge_through(&collaborator, checkpoint)?;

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
            let mut wait = period;

            for key in self.keys {
                let ready_at = next_periodic[key].max(retry_after[key]);
                wait = wait.min(ready_at.saturating_duration_since(now));
            }

            listener.wait(wait)?;
        }
    }

    fn visit(&self, key: &str) -> io::Result<()> {
        let directory = self.team.directory(key)?;
        let _lock = DirectoryLock::session(&directory)?;

        Identity::load(&directory)?
            .ok_or_else(|| io::Error::other("Missing identity"))?;

        let persona = Persona::load(&directory)?
            .ok_or_else(|| io::Error::other("Missing persona"))?;

        let persona = persona.prompt()?;

        let catalog = ToolCatalog::merge([
            ToolCatalog::personal(),
            ToolCatalog::communication(),
            ToolCatalog::web(),
        ])
        .into_value();

        let mut environment = PersonalEnvironment::open(
            EmptyEnvironment,
            &directory,
            Some(self.team),
            Some(key),
        )?;

        Engine::new(
            self.model,
            &persona,
            &directory,
            &catalog,
        )
        .run(&mut environment)
    }
}
