use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::collaborators::{
    Registry,
    attention::Attention,
    attention_listener::AttentionListener,
    identity_store::load_identity,
    session_lock::SessionLock,
    sessions::{
        environment::Environment,
        personal_environment::PersonalEnvironment,
        run_engine::run_engine,
    },
};

use crate::tools::{
    communication_catalog,
    personal_catalog,
};

const FAILURE_RETRY_DELAY: Duration = Duration::from_secs(30);

struct Desk;

impl Environment for Desk {
    fn context(&self) -> io::Result<Value> {
        Ok(json!({}))
    }

    fn execute(&mut self, _: Value) -> io::Result<Value> {
        Err(io::Error::other("Unavailable tool"))
    }
}

fn visit(
    team: &Registry,
    key: &str,
    model: &str,
) -> io::Result<()> {
    let directory = team.directory(key)?;
    let _lock = SessionLock::acquire(&directory)?;

    let identity = load_identity(&directory)?
        .ok_or_else(|| io::Error::other("Missing identity"))?;

    let catalog: Vec<_> = [
        personal_catalog(),
        communication_catalog(),
        crate::tools::web_catalog(),
    ]
    .into_iter()
    .flat_map(|value| {
        value.as_array().cloned().unwrap_or_default()
    })
    .collect();

    let catalog = Value::Array(catalog);

    let mut environment = PersonalEnvironment::open(
        Desk,
        &directory,
        Some(team),
        Some(key),
    )?;

    run_engine(
        model,
        identity.persona(),
        &directory,
        &catalog,
        &mut environment,
    )
}

pub(crate) fn work(
    team: &Registry,
    model: &str,
    keys: &[String],
    interval: u64,
) -> io::Result<()> {
    if keys.is_empty()
        || model.trim().is_empty()
        || (interval != 0 && interval < 60)
    {
        return Err(io::Error::other(
            "Provide model, collaborators and interval >= 60 or 0",
        ));
    }

    let directory = team.root().join("scheduler");
    fs::create_dir_all(&directory)?;

    let _worker = SessionLock::acquire(&directory)?;
    let listener = AttentionListener::open(team.root())?;
    let mut seen = BTreeSet::new();

    for key in keys {
        if !seen.insert(key)
            || team.show(key)?["status"] != "initialized"
        {
            return Err(io::Error::other(format!(
                "Invalid or duplicate worker: {key}",
            )));
        }
    }

    if interval == 0 {
        let mut failed = false;

        for key in keys {
            let collaborator = team.directory(key)?;
            let checkpoint = Attention::checkpoint(&collaborator)?;

            match visit(team, key, model) {
                Ok(()) => {
                    Attention::acknowledge_through(
                        &collaborator,
                        checkpoint,
                    )?;
                }
                Err(error) => {
                    failed = true;
                    eprintln!("{key}: {error}");
                }
            }
        }

        return if failed {
            Err(io::Error::other("Incomplete round"))
        } else {
            Ok(())
        };
    }

    let period = Duration::from_secs(interval);
    let now = Instant::now();

    let mut next_periodic = keys
        .iter()
        .map(|key| (key.clone(), now))
        .collect::<BTreeMap<_, _>>();

    let mut retry_after = keys
        .iter()
        .map(|key| (key.clone(), now))
        .collect::<BTreeMap<_, _>>();

    loop {
        let now = Instant::now();
        let mut ran = false;

        for key in keys {
            let collaborator = team.directory(key)?;
            let due = now >= next_periodic[key];
            let pending = Attention::has_pending(&collaborator)?;

            if (!due && !pending) || now < retry_after[key] {
                continue;
            }

            ran = true;
            let checkpoint = Attention::checkpoint(&collaborator)?;

            match visit(team, key, model) {
                Ok(()) => {
                    Attention::acknowledge_through(
                        &collaborator,
                        checkpoint,
                    )?;

                    next_periodic.insert(
                        key.clone(),
                        Instant::now() + period,
                    );
                    retry_after.insert(key.clone(), Instant::now());
                }

                Err(error) => {
                    eprintln!("{key}: {error}");

                    retry_after.insert(
                        key.clone(),
                        Instant::now() + FAILURE_RETRY_DELAY,
                    );
                }
            }
        }

        if ran {
            continue;
        }

        let now = Instant::now();
        let mut wait = period;

        for key in keys {
            let ready_at = next_periodic[key].max(retry_after[key]);
            wait = wait.min(ready_at.saturating_duration_since(now));
        }

        listener.wait(wait)?;
    }
}
