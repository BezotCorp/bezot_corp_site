use std::{collections::BTreeSet, io, path::Path};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use bezotcorp_site_filesystem::{Directory, File, RelativePath};

use crate::collaborators::{RecordArchive, Task};

const MAXIMUM_BYTES: usize = 16 * 1024 * 1024;
const PAGE_SIZE: usize = 5;

#[derive(Debug, Default, Deserialize, Serialize)]
pub(crate) struct TaskBoard {
    tasks: Vec<Task>,
    notifications: Vec<(String, String)>,
}

impl TaskBoard {
    pub(crate) fn load(root: &Path) -> io::Result<Self> {
        let directory = Directory::open(root)?;
        let path = RelativePath::new("tasks.json")?;

        if directory.entry_kind(&path)?.is_none() {
            return Ok(Self::default());
        }

        let bytes = File::read_bounded(&directory, &path, MAXIMUM_BYTES)?;
        let board: Self = serde_json::from_slice(&bytes).map_err(io::Error::other)?;
        let mut ids = BTreeSet::new();
        for task in &board.tasks {
            task.validate()?;
            if !ids.insert(task.id()?) {
                return Err(io::Error::other("Duplicate task identifier"));
            }
        }
        let mut notifications = BTreeSet::new();
        for (target, event) in &board.notifications {
            let (id, status) = event
                .split_once(':')
                .ok_or_else(|| io::Error::other("Invalid task notification"))?;
            let task = board
                .tasks
                .iter()
                .find(|task| task.has_id(id))
                .ok_or_else(|| io::Error::other("Task notification has no task"))?;
            let valid = match status {
                "pending" | "cancelled" => task.recipient() == Some(target.as_str()),
                "accepted" | "declined" | "completed" => task.is_sent_by(target),
                _ => false,
            };
            if !valid || !notifications.insert((target, event)) {
                return Err(io::Error::other("Invalid or duplicate task notification"));
            }
        }
        Ok(board)
    }

    pub(crate) fn save(&self, root: &Path) -> io::Result<()> {
        let directory = Directory::open(root)?;
        let path = RelativePath::new("tasks.json")?;

        let bytes = serde_json::to_vec(self).map_err(io::Error::other)?;

        if bytes.len() > MAXIMUM_BYTES {
            return Err(io::Error::other("Task storage limit"));
        }

        File::replace(&directory, &path, &bytes)?;
        #[cfg(unix)]
        bezotcorp_site_filesystem::Directory::sync(root)?;
        Ok(())
    }

    pub(crate) fn enqueue_notification(&mut self, target: String, event: String) {
        if !self
            .notifications
            .contains(&(target.clone(), event.clone()))
        {
            self.notifications.push((target, event));
        }
    }

    pub(crate) fn deliver_notifications(
        &mut self,
        mut deliver: impl FnMut(&str, &str) -> io::Result<()>,
    ) -> (bool, Option<io::Error>) {
        let before = self.notifications.len();
        let mut failure = None;
        self.notifications.retain(|(target, event)| {
            if let Err(error) = deliver(target, event) {
                failure.get_or_insert(error);
                true
            } else {
                false
            }
        });
        (before != self.notifications.len(), failure)
    }

    pub(crate) fn list(&self, root: &Path, key: &str, offset: usize) -> io::Result<Value> {
        let mut remaining = offset;
        let mut items = Vec::new();
        for task in self
            .tasks
            .iter()
            .rev()
            .filter(|task| task.is_visible_to(key))
        {
            if remaining > 0 {
                remaining -= 1;
            } else {
                items.push(task.summary());
                if items.len() == PAGE_SIZE {
                    return Ok(json!(items));
                }
            }
        }

        let active = self
            .tasks
            .iter()
            .map(Task::id)
            .collect::<io::Result<BTreeSet<_>>>()?;
        let archive = RecordArchive::open(root)?;
        for id in archive.ids()?.into_iter().rev() {
            if active.contains(id.as_str()) {
                continue;
            }

            let task = Self::archived(root, &id)?
                .ok_or_else(|| io::Error::other("Missing archived task"))?;
            if !task.is_visible_to(key) {
                continue;
            }
            if remaining > 0 {
                remaining -= 1;
                continue;
            }
            items.push(task.summary());
            if items.len() == PAGE_SIZE {
                break;
            }
        }

        Ok(json!(items))
    }

    /// Move only terminal tasks whose notifications have been delivered.
    /// The archive is written before the active copy is removed.
    pub(crate) fn archive_completed(&mut self, root: &Path) -> io::Result<()> {
        let archive = RecordArchive::open(root)?;
        let mut completed = BTreeSet::new();
        for task in self.tasks.iter().filter(|task| !task.is_active()) {
            let id = task.id()?;
            if self.notifications.iter().any(|(_, event)| {
                event
                    .split_once(':')
                    .is_some_and(|(task_id, _)| task_id == id)
            }) {
                continue;
            }
            archive.write(id, task)?;
            completed.insert(id.to_string());
        }
        if !completed.is_empty() {
            self.tasks
                .retain(|task| !task.id().is_ok_and(|id| completed.contains(id)));
            self.save(root)?;
        }
        Ok(())
    }

    fn archived(root: &Path, id: &str) -> io::Result<Option<Task>> {
        let task = RecordArchive::open(root)?.read::<Task>(id)?;
        if let Some(task) = &task {
            task.validate()?;
            if task.id()? != id || task.is_active() {
                return Err(io::Error::other("Invalid archived task"));
            }
        }
        Ok(task)
    }

    pub(crate) fn task(&self, root: &Path, key: &str, id: &str) -> io::Result<Task> {
        if let Some(task) = self.tasks.iter().find(|task| task.has_id(id)) {
            if task.is_visible_to(key) {
                return Ok(task.clone());
            }
        } else if let Some(task) = Self::archived(root, id)?
            && task.is_visible_to(key)
        {
            return Ok(task);
        }
        Err(io::Error::new(io::ErrorKind::NotFound, "Unknown task"))
    }

    pub(crate) fn position(&self, key: &str, id: &str) -> io::Result<usize> {
        self.tasks
            .iter()
            .position(|task| task.is_visible_to(key) && task.has_id(id))
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Unknown task"))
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

    pub(crate) fn require_new_id(&self, root: &Path, id: &str) -> io::Result<()> {
        if self.tasks.iter().any(|task| task.has_id(id)) || Self::archived(root, id)?.is_some() {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "Task identifier already exists",
            ));
        }
        Ok(())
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
    ) -> io::Result<(Value, bool)> {
        let mut task = self.tasks[position].clone();
        task.transition(key, status, report)?;
        task.validate()?;
        if task.to_value() == self.tasks[position].to_value() {
            return Ok((task.to_value(), false));
        }
        self.tasks.remove(position);
        Ok((self.push(task), true))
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
