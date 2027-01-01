use std::{
    fs, io,
    path::{Path, PathBuf},
    time::Duration,
};

use bezotcorp_site_communication::LocalSignal;
use bezotcorp_site_filesystem::{Directory, File, RelativePath};

const CROSS_PROCESS_RESCAN: Duration = Duration::from_secs(1);
const ADDRESS_FILE: &str = "attention-address";

pub(crate) struct AttentionListener {
    signal: LocalSignal,
    path: PathBuf,
    address: String,
}

impl AttentionListener {
    pub(crate) fn open(scheduler: &Path) -> io::Result<Self> {
        fs::create_dir_all(scheduler)?;

        let signal = LocalSignal::bind()?;
        let address = signal.address()?.to_string();
        let path = scheduler.join(ADDRESS_FILE);
        let directory = Directory::open(scheduler)?;
        let relative = RelativePath::new(ADDRESS_FILE)?;

        File::replace(&directory, &relative, address.as_bytes())?;

        Ok(Self {
            signal,
            path,
            address,
        })
    }

    pub(crate) fn wait(&self, maximum: Duration) -> io::Result<()> {
        self.signal.wait(maximum.min(CROSS_PROCESS_RESCAN))
    }
}

impl Drop for AttentionListener {
    fn drop(&mut self) {
        if fs::read_to_string(&self.path).is_ok_and(|value| value.trim() == self.address) {
            let _ = fs::remove_file(&self.path);
        }
    }
}
