use std::fs;
use std::io;
use std::net::UdpSocket;
use std::path::{Path, PathBuf};
use std::time::Duration;

use bezotcorp_site_filesystem::{Directory, File, RelativePath};

const CROSS_PROCESS_RESCAN: Duration = Duration::from_secs(1);
const ADDRESS_FILE: &str = "attention-address";

pub(crate) struct AttentionListener {
    socket: UdpSocket,
    path: PathBuf,
    address: String,
}

impl AttentionListener {
    pub(crate) fn open(root: &Path) -> io::Result<Self> {
        let scheduler = root.join("scheduler");
        fs::create_dir_all(&scheduler)?;

        let socket = UdpSocket::bind(("127.0.0.1", 0))?;
        let address = socket.local_addr()?.to_string();
        let path = scheduler.join(ADDRESS_FILE);
        let directory = Directory::open(&scheduler)?;
        let relative = RelativePath::new(ADDRESS_FILE)?;

        File::replace(&directory, &relative, address.as_bytes())?;

        Ok(Self {
            socket,
            path,
            address,
        })
    }

    pub(crate) fn wait(&self, maximum: Duration) -> io::Result<()> {
        if maximum.is_zero() {
            return Ok(());
        }

        self.socket
            .set_read_timeout(Some(maximum.min(CROSS_PROCESS_RESCAN)))?;

        let mut buffer = [0_u8; 1];

        match self.socket.recv_from(&mut buffer) {
            Ok(_) => Ok(()),
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) =>
            {
                Ok(())
            }
            Err(error) => Err(error),
        }
    }
}

impl Drop for AttentionListener {
    fn drop(&mut self) {
        if fs::read_to_string(&self.path).is_ok_and(|value| value.trim() == self.address) {
            let _ = fs::remove_file(&self.path);
        }
    }
}
