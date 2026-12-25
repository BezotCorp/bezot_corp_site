use std::{collections::BTreeSet, io, path::Path};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use bezotcorp_site_filesystem::{Directory, File, RelativePath};

use crate::collaborators::Task;

const MAXIMUM_BYTES: usize = 16 * 1024 * 1024;
const PAGE_SIZE: usize = 5;

#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(transparent)]
pub(crate) struct TaskBoard {
    tasks: Vec<Task>,
}

impl TaskBoard {
    pub(crate) fn load(root: &Path) -> io::Result<Self> {
        let directory = Directory::open(root)?;
        let path = RelativePath::new("tasks.json")?;

        if directory.entry_kind(&path)?.is_none() {
            return Ok(Self::default());
        }

        serde_json::from_slice(&File::read(&directory, &path)?).map_err(io::Error::other)
    }

    pub(crate) fn save(&self, root: &Path) -> io::Result<()> {
        let directory = Directory::open(root)?;
        let path = RelativePath::new("tasks.json")?;

        let bytes = serde_json::to_vec(self).map_err(io::Error::other)?;

        if bytes.len() > MAXIMUM_BYTES {
            return Err(io::Error::other("Task storage limit"));
        }

        File::replace(&directory, &path, &bytes)?;

        Ok(())
    }

    pub(crate) fn all(&self) -> Vec<Value> {
        self.tasks.iter().map(Task::to_value).collect()
    }

    pub(crate) fn list(&self, key: &str, offset: usize) -> Value {
        let items: Vec<_> = self
            .tasks
            .iter()
            .rev()
            .filter(|task| task.is_visible_to(key))
            .skip(offset)
            .take(PAGE_SIZE)
            .map(Task::summary)
            .collect();

        json!(items)
    }

    pub(crate) fn position(&self, key: &str, id: &str) -> io::Result<usize> {
        self.tasks
            .iter()
            .position(|task| task.is_visible_to(key) && task.has_id(id))
            .ok_or_else(|| io::Error::other("Unknown task"))
    }

    pub(crate) fn read(&self, position: usize) -> Value {
        self.tasks[position].to_value()
    }

    pub(crate) fn find_repeat(
        &self,
        sender: &str,
        recipient: &str,
        subject: &str,
        content: &str,
    ) -> Option<&Task> {
        self.tasks
            .iter()
            .find(|task| task.repeats(sender, recipient, subject, content))
    }

    pub(crate) fn push(&mut self, task: Task) -> Value {
        let row = task.to_value();

        self.tasks.push(task);

        row
    }

    pub(crate) fn transition(
        &mut self,
        position: usize,
        key: &str,
        status: &str,
        report: &str,
    ) -> io::Result<Value> {
        let mut task = self.tasks.remove(position);

        task.transition(key, status, report)?;

        Ok(self.push(task))
    }

    pub(crate) fn would_cycle(&self, from: &str, to: &str) -> bool {
        let mut queue = vec![to.to_owned()];
        let mut seen = BTreeSet::new();

        while let Some(key) = queue.pop() {
            if key == from {
                return true;
            }

            if seen.insert(key.clone()) {
                for task in self
                    .tasks
                    .iter()
                    .filter(|task| task.is_active() && task.is_sent_by(&key))
                {
                    if let Some(next) = task.recipient() {
                        queue.push(next.to_owned());
                    }
                }
            }
        }

        false
    }
}
