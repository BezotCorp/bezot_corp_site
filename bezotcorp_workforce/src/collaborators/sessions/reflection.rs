use std::{io, path::Path};

use crate::collaborators::{DirectoryLock, LongTermMemory, Persona, WorkingMemory};

/// An individual cognitive operation. It does not open organizational
/// resources, resolve professional permissions or execute external actions.
pub(crate) struct Reflection;

impl Reflection {
    pub(crate) fn run(directory: &Path, model: &str) -> io::Result<()> {
        if model.trim().is_empty() {
            return Err(io::Error::other("Missing inference model"));
        }

        let lock = DirectoryLock::session(directory)?;
        let persona = Persona::load(directory)?
            .ok_or_else(|| io::Error::other("Missing persona"))?
            .prompt()?;

        let result = Self::run_locked(directory, model, &persona);
        drop(lock);
        result
    }

    /// The caller already holds the collaborator's individual session lock.
    pub(crate) fn run_locked(directory: &Path, model: &str, persona: &str) -> io::Result<()> {
        let notes = WorkingMemory::load(directory)?;
        let mut memory = LongTermMemory::load(directory)?;

        memory.consolidate(directory, model, persona, &notes)
    }
}
