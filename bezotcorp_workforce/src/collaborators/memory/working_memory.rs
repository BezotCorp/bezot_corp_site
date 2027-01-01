use std::{collections::BTreeSet, io, path::Path};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use bezotcorp_site_common::invalid_data;
use bezotcorp_site_filesystem::{Directory, File, RelativePath};

use crate::collaborators::Note;

const MAXIMUM_NOTES: usize = 256;
const MAXIMUM_CONTEXT_BYTES: usize = 4096;
const MAXIMUM_STORAGE_BYTES: usize = 2 * 1024 * 1024;

#[derive(Debug, Default, Deserialize, Serialize)]
pub(crate) struct WorkingMemory {
    notes: Vec<Note>,
}

impl WorkingMemory {
    pub(crate) fn load(directory: &Path) -> io::Result<Self> {
        let directory = Directory::open(directory)?;
        let path = RelativePath::new("working-memory.json")?;

        if directory.entry_kind(&path)?.is_none() {
            return Ok(Self::default());
        }

        let content = File::read_bounded(&directory, &path, MAXIMUM_STORAGE_BYTES)?;

        let memory: Self = serde_json::from_slice(&content).map_err(invalid_data)?;
        memory.validate()?;
        Ok(memory)
    }

    pub(crate) fn save(&self, directory: &Path) -> io::Result<()> {
        self.validate()?;
        let directory = Directory::open(directory)?;
        let path = RelativePath::new("working-memory.json")?;

        let content = serde_json::to_vec_pretty(self).map_err(invalid_data)?;

        if content.len() > MAXIMUM_STORAGE_BYTES {
            return Err(invalid_data("Working memory storage limit exceeded"));
        }

        File::replace(&directory, &path, &content).map_err(io::Error::from)
    }

    pub(crate) fn context(&self, _scope: &BTreeSet<String>) -> io::Result<Value> {
        let mut notes = Vec::new();

        for note in self.notes.iter().rev() {
            notes.push(note.summary());

            let size = serde_json::to_vec(&notes).map_err(invalid_data)?.len();

            if size > MAXIMUM_CONTEXT_BYTES - 128 {
                notes.pop();
                break;
            }
        }

        Ok(json!({
            "count": self.notes.len(),
            "recent_notes": notes,
        }))
    }

    pub(crate) fn list(&self, offset: usize, _scope: Option<&BTreeSet<String>>) -> Value {
        let notes: Vec<_> = self
            .notes
            .iter()
            .rev()
            .skip(offset)
            .take(10)
            .map(Note::summary)
            .collect();

        json!({
            "count": self.notes.len(),
            "offset": offset,
            "notes": notes,
        })
    }

    pub(crate) fn read(&self, id: &str, _scope: Option<&BTreeSet<String>>) -> io::Result<Value> {
        let note = self
            .notes
            .iter()
            .find(|note| note.id() == id)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Unknown note"))?;

        serde_json::to_value(note).map_err(invalid_data)
    }

    pub(crate) fn create(
        &mut self,
        title: &str,
        content: &str,
        _scope: &BTreeSet<String>,
    ) -> io::Result<Value> {
        if self.notes.len() >= MAXIMUM_NOTES {
            return Err(io::Error::other("Working memory note limit reached"));
        }

        let note = Note::new(title, content)?;
        let summary = note.summary();

        self.notes.push(note);

        Ok(summary)
    }

    pub(crate) fn update(
        &mut self,
        id: &str,
        title: &str,
        content: &str,
        _scope: &BTreeSet<String>,
    ) -> io::Result<Value> {
        let position = self.position(id)?;

        self.notes[position].update(title, content)?;

        let note = self.notes.remove(position);
        let summary = note.summary();

        self.notes.push(note);

        Ok(summary)
    }

    pub(crate) fn remove(&mut self, id: &str, _scope: &BTreeSet<String>) -> io::Result<Value> {
        let position = self.position(id)?;

        self.notes.remove(position);

        Ok(json!({
            "id": id,
            "deleted": true,
        }))
    }

    /// Shared individual note actions. The caller holds the personal session
    /// lock for mutations. Organizational permissions have no part in this
    /// operation; the caller must authorize the action itself.
    pub(crate) fn execute(&mut self, directory: &Path, action: &Value) -> io::Result<Value> {
        let field = |name: &str| {
            action.get(name).and_then(Value::as_str).ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!("Missing note field: {name}"),
                )
            })
        };
        let scope = BTreeSet::new();
        let kind = field("type")?;

        let result = match kind {
            "list_notes" => {
                let offset = match action.get("offset") {
                    None => 0,
                    Some(value) => value
                        .as_u64()
                        .ok_or_else(|| invalid_data("Invalid note offset"))?,
                };
                return Ok(self.list(usize::try_from(offset).map_err(invalid_data)?, None));
            }
            "read_note" => return self.read(field("id")?, None),
            "create_note" => self.create(field("title")?, field("content")?, &scope),
            "update_note" => self.update(field("id")?, field("title")?, field("content")?, &scope),
            "delete_note" => self.remove(field("id")?, &scope),
            _ => return Err(invalid_data("Invalid individual note action")),
        };

        // Do not retain an unsaved mutation in a long-running session.
        match result.and_then(|value| self.save(directory).map(|()| value)) {
            Ok(value) => Ok(value),
            Err(error) => {
                *self = Self::load(directory)?;
                Err(error)
            }
        }
    }

    pub(crate) fn snapshot(&self, maximum_bytes: usize) -> io::Result<Value> {
        let mut notes = Vec::new();

        for note in self.notes.iter().rev() {
            let value = serde_json::to_value(note).map_err(invalid_data)?;

            notes.push(value);

            if serde_json::to_vec(&notes).map_err(invalid_data)?.len() > maximum_bytes {
                notes.pop();
                break;
            }
        }

        notes.reverse();
        Ok(Value::Array(notes))
    }

    fn validate(&self) -> io::Result<()> {
        if self.notes.len() > MAXIMUM_NOTES {
            return Err(invalid_data("Too many working memory notes"));
        }
        let mut ids = std::collections::BTreeSet::new();
        for note in &self.notes {
            note.validate_record()?;
            if !ids.insert(note.id()) {
                return Err(invalid_data("Duplicate note identifier"));
            }
        }
        Ok(())
    }

    fn position(&self, id: &str) -> io::Result<usize> {
        self.notes
            .iter()
            .position(|note| note.id() == id)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Unknown note"))
    }
}
