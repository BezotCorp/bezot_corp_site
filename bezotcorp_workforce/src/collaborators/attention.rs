use std::fs;
use std::io;
use std::net::{SocketAddr, UdpSocket};
use std::path::Path;

use bezotcorp_site_common::{invalid_data, today_yyyy_mm_dd};
use bezotcorp_site_filesystem::{Directory, File, RelativePath};

use crate::collaborators::attention_state::AttentionState;
use crate::collaborators::session_lock::SessionLock;

const MAXIMUM_EVENTS: usize = 4096;

pub(crate) struct Attention;

impl Attention {
    pub(crate) fn notify(
        directory: &Path,
        kind: &str,
        id: &str,
    ) -> io::Result<()> {
        if kind.trim().is_empty() || id.trim().is_empty() {
            return Err(invalid_data("Invalid attention event"));
        }

        let root = directory.join("attention");
        fs::create_dir_all(&root)?;

        let _lock = SessionLock::acquire(&root)?;
        let mut state = Self::load(&root)?;

        if state.has_event(kind, id) {
            Self::notify_worker(directory);
            return Ok(());
        }

        state.append(kind, id, today_yyyy_mm_dd())?;

        if state.event_count() > MAXIMUM_EVENTS {
            state.retain_unacknowledged();
        }

        if state.event_count() > MAXIMUM_EVENTS {
            return Err(io::Error::other(
                "Too many unacknowledged attention events",
            ));
        }

        Self::save(&root, &state)?;
        Self::notify_worker(directory);

        Ok(())
    }

    pub(crate) fn checkpoint(directory: &Path) -> io::Result<u64> {
        let root = directory.join("attention");

        if !root.try_exists()? {
            return Ok(0);
        }

        Ok(Self::load(&root)?.next_sequence())
    }

    pub(crate) fn has_pending(directory: &Path) -> io::Result<bool> {
        let root = directory.join("attention");

        if !root.try_exists()? {
            return Ok(false);
        }

        let state = Self::load(&root)?;

        Ok(state.next_sequence() > state.acknowledged())
    }

    pub(crate) fn acknowledge_through(
        directory: &Path,
        checkpoint: u64,
    ) -> io::Result<()> {
        let root = directory.join("attention");

        if !root.try_exists()? {
            return Ok(());
        }

        let _lock = SessionLock::acquire(&root)?;
        let mut state = Self::load(&root)?;
        let acknowledged = checkpoint.min(state.next_sequence());

        if acknowledged <= state.acknowledged() {
            return Ok(());
        }

        state.acknowledge_through(acknowledged);
        Self::save(&root, &state)
    }

    fn notify_worker(directory: &Path) {
        let Some(root) = directory
            .parent()
            .and_then(Path::parent)
        else {
            return;
        };

        let path = root.join("scheduler").join("attention-address");
        let Ok(value) = fs::read_to_string(path) else {
            return;
        };

        let Ok(address) = value.trim().parse::<SocketAddr>() else {
            return;
        };

        if !address.ip().is_loopback() {
            return;
        }

        if let Ok(socket) = UdpSocket::bind(("127.0.0.1", 0)) {
            let _ = socket.send_to(&[1], address);
        }
    }

    fn load(root: &Path) -> io::Result<AttentionState> {
        let directory = Directory::open(root)?;
        let path = RelativePath::new("state.json")?;

        if directory.entry_kind(&path)?.is_none() {
            return Ok(AttentionState::default());
        }

        let content = File::read(&directory, &path)?;
        serde_json::from_slice(&content).map_err(invalid_data)
    }

    fn save(root: &Path, state: &AttentionState) -> io::Result<()> {
        let directory = Directory::open(root)?;
        let path = RelativePath::new("state.json")?;
        let content = serde_json::to_vec_pretty(state)
            .map_err(invalid_data)?;

        File::replace(&directory, &path, &content)
            .map_err(io::Error::from)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io;

    use bezotcorp_site_common::new_uuid;

    use crate::collaborators::attention::Attention;

    #[test]
    fn acknowledgement_does_not_consume_newer_events() -> io::Result<()> {
        let root = std::env::temp_dir().join(
            format!("workforce-attention-{}", new_uuid()),
        );

        fs::create_dir_all(&root)?;

        let result = (|| -> io::Result<()> {
            Attention::notify(&root, "message", "first")?;
            let checkpoint = Attention::checkpoint(&root)?;
            Attention::notify(&root, "message", "second")?;
            Attention::acknowledge_through(&root, checkpoint)?;

            assert!(Attention::has_pending(&root)?);

            let latest = Attention::checkpoint(&root)?;
            Attention::acknowledge_through(&root, latest)?;

            assert!(!Attention::has_pending(&root)?);

            Ok(())
        })();

        fs::remove_dir_all(&root)?;
        result
    }
}
