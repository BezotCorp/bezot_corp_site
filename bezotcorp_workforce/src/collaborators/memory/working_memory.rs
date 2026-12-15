use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use bezotcorp_site_common::invalid_data;
use bezotcorp_site_filesystem::{
    Directory, File, RelativePath,
};

use crate::collaborators::memory::Note;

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

        let content = File::read(&directory, &path)?;

        if content.len() > MAXIMUM_STORAGE_BYTES {
            return Err(invalid_data(
                "Working memory storage limit exceeded",
            ));
        }

        serde_json::from_slice(&content).map_err(invalid_data)
    }

    pub(crate) fn save(
        &self,
        directory: &Path,
    ) -> io::Result<()> {
        let directory = Directory::open(directory)?;
        let path = RelativePath::new("working-memory.json")?;

        let content = serde_json::to_vec_pretty(self)
            .map_err(invalid_data)?;

        if content.len() > MAXIMUM_STORAGE_BYTES {
            return Err(invalid_data(
                "Working memory storage limit exceeded",
            ));
        }

        File::replace(&directory, &path, &content)
            .map_err(io::Error::from)
    }

    pub(crate) fn context(&self) -> io::Result<Value> {
        let mut notes = Vec::new();

        for note in self.notes.iter().rev() {
            notes.push(note.summary());

            let size = serde_json::to_vec(&notes)
                .map_err(invalid_data)?
                .len();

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

    pub(crate) fn list(&self, offset: usize) -> Value {
        let notes: Vec<_> = self.notes.iter()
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

    pub(crate) fn read(&self, id: &str) -> io::Result<Value> {
        let note = self.notes.iter()
            .find(|note| note.id() == id)
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::NotFound,
                    "Unknown note",
                )
            })?;

        serde_json::to_value(note).map_err(invalid_data)
    }

    pub(crate) fn create(
        &mut self,
        title: &str,
        content: &str,
    ) -> io::Result<Value> {
        if self.notes.len() >= MAXIMUM_NOTES {
            return Err(io::Error::other(
                "Working memory note limit reached",
            ));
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
    ) -> io::Result<Value> {
        let position = self.position(id)?;

        self.notes[position].update(title, content)?;

        let note = self.notes.remove(position);
        let summary = note.summary();

        self.notes.push(note);

        Ok(summary)
    }

    pub(crate) fn remove(
        &mut self,
        id: &str,
    ) -> io::Result<Value> {
        let position = self.position(id)?;

        self.notes.remove(position);

        Ok(json!({
            "id": id,
            "deleted": true,
        }))
    }

    pub(crate) fn snapshot(
        &self,
        maximum_bytes: usize,
    ) -> io::Result<Value> {
        let mut notes = Vec::new();

        for note in self.notes.iter().rev() {
            let value = serde_json::to_value(note)
                .map_err(invalid_data)?;

            notes.push(value);

            if serde_json::to_vec(&notes)
                .map_err(invalid_data)?
                .len()
                > maximum_bytes
            {
                notes.pop();
                break;
            }
        }

        notes.reverse();
        Ok(Value::Array(notes))
    }

    fn position(&self, id: &str) -> io::Result<usize> {
        self.notes.iter()
            .position(|note| note.id() == id)
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::NotFound,
                    "Unknown note",
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use crate::collaborators::memory::WorkingMemory;

    #[test]
    fn creates_updates_and_removes_notes() {
        let mut memory = WorkingMemory::default();

        let created = memory.create(
            "Article",
            "Complete the translation",
        ).unwrap();

        let id = created["id"].as_str().unwrap();

        memory.update(
            id,
            "Article",
            "Translation completed",
        ).unwrap();

        assert_eq!(
            memory.read(id).unwrap()["content"],
            "Translation completed",
        );

        memory.remove(id).unwrap();

        assert!(memory.read(id).is_err());
    }

    #[test]
    fn context_is_bounded() {
        let mut memory = WorkingMemory::default();

        for index in 0..100 {
            memory.create(
                &format!("Note {index}"),
                &"a".repeat(4000),
            ).unwrap();
        }

        let context = memory.context().unwrap();

        assert!(
            serde_json::to_vec(&context).unwrap().len()
                <= 4096
        );

        assert_eq!(context["count"], 100);
    }

    #[test]
    fn rejects_empty_notes() {
        let mut memory = WorkingMemory::default();

        assert!(memory.create("", "content").is_err());
        assert!(memory.create("title", "").is_err());
    }
}
