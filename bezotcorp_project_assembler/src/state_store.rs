use std::{io, path::Path};

use bezotcorp_site_common::invalid_data;
use bezotcorp_site_filesystem::{Directory, Error, RelativePath, Binary, Ron};

use crate::{assembler_state::AssemblerState, confined_directory::reject_symbolic_links};

const STATE_DIRECTORY: &str = "prebuild/.assembler";
const STATE_RON: &str = "prebuild/.assembler/state.ron";
const STATE_BIN: &str = "prebuild/.assembler/state.bin";

/// Reads the state of the previous assembly: the binary state first, the RON
/// state when the binary one is unreadable. The RON state is the recovery
/// copy of the binary one.
pub(crate) fn load_state(project_root: &Path) -> io::Result<Option<AssemblerState>> {
    let project = Directory::open(project_root)?;
    let bin_path = RelativePath::new(STATE_BIN)?;
    let ron_path = RelativePath::new(STATE_RON)?;

    reject_symbolic_links(&project, &bin_path, "assembler state")?;
    reject_symbolic_links(&project, &ron_path, "assembler state")?;

    let binary_error = match Binary::read::<AssemblerState>(&project, &bin_path) {
        Ok(state) if state.has_supported_version() => return Ok(Some(state)),
        Ok(_) => Some(io::Error::new(
            io::ErrorKind::InvalidData,
            "unsupported or incomplete binary state",
        )),
        Err(Error::Io(error)) if error.kind() == io::ErrorKind::NotFound => None,
        Err(Error::Io(error)) => return Err(error),
        Err(error) => Some(error.into()),
    };

    match Ron::read::<AssemblerState>(&project, &ron_path) {
        Ok(state) => {
            if !state.has_supported_version() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "unsupported RON state version",
                ));
            }

            if let Some(error) = binary_error {
                eprintln!("assembler: invalid binary state ({error}); using RON state");
            }

            Ok(Some(state))
        }
        Err(Error::Io(error)) if error.kind() == io::ErrorKind::NotFound => match binary_error {
            Some(error) => Err(error),
            None => Ok(None),
        },
        Err(Error::Deserialization(message)) => Err(invalid_data(message)),
        Err(error) => Err(error.into()),
    }
}

/// Writes both copies of the state. The two writes are individually atomic,
/// but they are not one transaction: an interruption between them leaves a
/// binary state and a RON state of different assemblies, and the binary one
/// is read first.
pub(crate) fn store_state(state: &AssemblerState) -> io::Result<()> {
    let project = Directory::open(&state.project_root)?;
    let directory = RelativePath::new(STATE_DIRECTORY)?;
    let ron_path = RelativePath::new(STATE_RON)?;
    let bin_path = RelativePath::new(STATE_BIN)?;

    reject_symbolic_links(&project, &directory, "assembler state")?;
    project.create_directories(&directory)?;
    reject_symbolic_links(&project, &ron_path, "assembler state")?;
    reject_symbolic_links(&project, &bin_path, "assembler state")?;

    Ron::write(&project, &ron_path, state)?;
    Binary::write(&project, &bin_path, state)?;

    Ok(())
}
