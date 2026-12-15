use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use bezotcorp_site_common::invalid_data;
use bezotcorp_site_filesystem::{
    Directory, File, RelativePath,
};

use crate::collaborators::assignment::Assignment;
use crate::collaborators::identity_store::load_identity;
use crate::collaborators::registry::CollaboratorRecord;
use crate::collaborators::session_lock::SessionLock;

#[derive(Debug)]
pub(crate) struct Registry {
    root: PathBuf,
}

impl Registry {
    pub(crate) fn root(&self) -> &Path {
        &self.root
    }

    pub(crate) fn open(root: &Path) -> io::Result<Self> {
        fs::create_dir_all(root)?;

        let root = root.canonicalize()?;

        fs::create_dir_all(root.join("collaborators"))?;

        Ok(Self { root })
    }

    pub(crate) fn register(
        &self,
        key: &str,
    ) -> io::Result<String> {
        Self::validate_key(key)?;

        let _lock = SessionLock::acquire(&self.root)?;
        let mut records = self.load()?;

        if let Some(record) = records.get(key) {
            return Ok(record.id().to_string());
        }

        let record = CollaboratorRecord::new();
        let id = record.id().to_string();

        Self::validate_id(&id)?;

        if records.values().any(|entry| entry.id() == id) {
            return Err(io::Error::other(
                "Collaborator identifier collision",
            ));
        }

        records.insert(key.to_string(), record);

        self.save(&records)?;

        Ok(id)
    }

    pub(crate) fn directory(
        &self,
        key: &str,
    ) -> io::Result<PathBuf> {
        Self::validate_key(key)?;

        let records = self.load()?;

        let record = records.get(key).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                format!("Unknown collaborator: {key}"),
            )
        })?;

        self.personal_directory(record.id())
    }

    pub(crate) fn list(&self) -> io::Result<Value> {
        let records = self.load()?;

        let mut collaborators = Vec::new();

        for (key, record) in records {
            collaborators.push(
                self.describe(&key, &record)?,
            );
        }

        Ok(json!({
            "count": collaborators.len(),
            "collaborators": collaborators,
        }))
    }

    pub(crate) fn show(
        &self,
        key: &str,
    ) -> io::Result<Value> {
        Self::validate_key(key)?;

        let records = self.load()?;

        let record = records.get(key).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                format!("Unknown collaborator: {key}"),
            )
        })?;

        self.describe(key, record)
    }

    fn describe(
        &self,
        key: &str,
        record: &CollaboratorRecord,
    ) -> io::Result<Value> {
        let directory = self.personal_directory(record.id())?;

        let mut result = json!({
            "id": record.id(),
            "key": key,
            "created_at": record.created_at(),
            "status": "initializing",
        });

        if !directory.try_exists()? {
            return Ok(result);
        }

        let storage = Directory::open(&directory)?;
        let assignment_path = RelativePath::new(
            "assignment.json",
        )?;

        if storage.entry_kind(&assignment_path)?.is_some() {
            let assignment = Assignment::load(&directory)?;

            result["organization"] = json!(
                assignment.organization()
            );

            result["role"] = json!(assignment.role());

            result["tools"] = json!(assignment.tools());
        } else {
            return Ok(result);
        }

        if let Some(identity) = load_identity(&directory)? {
            result["name"] = json!(identity.full_name());
            result["status"] = json!("initialized");
        }

        Ok(result)
    }

    fn personal_directory(
        &self,
        id: &str,
    ) -> io::Result<PathBuf> {
        Self::validate_id(id)?;

        let parent = self.root.join("collaborators");

        if parent.symlink_metadata()?.file_type().is_symlink() {
            return Err(io::Error::other(
                "Invalid collaborator storage directory",
            ));
        }

        let directory = parent.join(id);

        match directory.symlink_metadata() {
            Ok(metadata) if !metadata.is_dir() => {
                return Err(io::Error::other(
                    "Invalid collaborator directory",
                ));
            }

            Ok(_) => {}

            Err(error)
                if error.kind() == io::ErrorKind::NotFound => {}

            Err(error) => return Err(error),
        }

        Ok(directory)
    }

    fn load(
        &self,
    ) -> io::Result<BTreeMap<String, CollaboratorRecord>> {
        let directory = Directory::open(&self.root)?;
        let path = RelativePath::new("registry.json")?;

        if directory.entry_kind(&path)?.is_none() {
            return Ok(BTreeMap::new());
        }

        let content = File::read(&directory, &path)?;

        let records: BTreeMap<String, CollaboratorRecord> =
            serde_json::from_slice(&content)
                .map_err(invalid_data)?;

        let mut identifiers = std::collections::BTreeSet::new();

        for (key, record) in &records {
            Self::validate_key(key)?;
            Self::validate_id(record.id())?;

            if !identifiers.insert(record.id()) {
                return Err(invalid_data(
                    "Duplicate collaborator identifier",
                ));
            }
        }

        Ok(records)
    }

    fn save(
        &self,
        records: &BTreeMap<String, CollaboratorRecord>,
    ) -> io::Result<()> {
        let directory = Directory::open(&self.root)?;
        let path = RelativePath::new("registry.json")?;

        let content = serde_json::to_vec_pretty(records)
            .map_err(invalid_data)?;

        File::replace(&directory, &path, &content)
            .map_err(io::Error::from)
    }

    fn validate_key(key: &str) -> io::Result<()> {
        if key.is_empty()
            || key.len() > 128
            || !key.bytes().all(|byte| {
                byte.is_ascii_lowercase()
                    || byte.is_ascii_digit()
                    || byte == b'-'
                    || byte == b'_'
            })
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Invalid collaborator key",
            ));
        }

        Ok(())
    }

    fn validate_id(id: &str) -> io::Result<()> {
        if id.len() != 36
            || !id.bytes().enumerate().all(|(index, byte)| {
                if matches!(index, 8 | 13 | 18 | 23) {
                    byte == b'-'
                } else {
                    byte.is_ascii_hexdigit()
                }
            })
        {
            return Err(invalid_data(
                "Invalid collaborator identifier",
            ));
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io;

    use bezotcorp_site_common::new_uuid;

    use crate::collaborators::registry::Registry;

    #[test]
    fn registration_preserves_existing_identifier()
        -> io::Result<()>
    {
        let root = std::env::temp_dir().join(
            format!("workforce-registry-{}", new_uuid()),
        );

        let result = (|| -> io::Result<()> {
            let registry = Registry::open(&root)?;

            let first = registry.register("editor")?;
            let second = registry.register("editor")?;

            assert_eq!(first, second);

            let reopened = Registry::open(&root)?;

            assert_eq!(
                reopened.register("editor")?,
                first,
            );

            assert_eq!(reopened.list()?["count"], 1);

            Ok(())
        })();

        fs::remove_dir_all(&root)?;

        result
    }

    #[test]
    fn collaborators_have_distinct_directories()
        -> io::Result<()>
    {
        let root = std::env::temp_dir().join(
            format!("workforce-registry-{}", new_uuid()),
        );

        let result = (|| -> io::Result<()> {
            let registry = Registry::open(&root)?;

            let first = registry.register("editor")?;
            let second = registry.register("translator")?;

            assert_ne!(first, second);

            assert_ne!(
                registry.directory("editor")?,
                registry.directory("translator")?,
            );

            Ok(())
        })();

        fs::remove_dir_all(&root)?;

        result
    }

    #[test]
    fn invalid_collaborator_keys_are_rejected()
        -> io::Result<()>
    {
        let root = std::env::temp_dir().join(
            format!("workforce-registry-{}", new_uuid()),
        );

        let result = (|| -> io::Result<()> {
            let registry = Registry::open(&root)?;

            for key in ["", "../editor", "/editor", "a/b"] {
                assert!(registry.register(key).is_err());
            }

            Ok(())
        })();

        fs::remove_dir_all(&root)?;

        result
    }
}
