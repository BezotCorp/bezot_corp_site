use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use bincode_next::config;
use ron::ser::PrettyConfig;

use crate::{assembler_state::AssemblerState, content_validator::invalid_data};

pub(crate) fn load_state(project_root: &Path) -> io::Result<Option<AssemblerState>> {
    let bin_path = state_bin_path(project_root);
    let ron_path = state_ron_path(project_root);

    reject_symlink(&project_root.join("prebuild"))?;
    reject_symlink(&state_dir(project_root))?;
    reject_symlink(&bin_path)?;
    reject_symlink(&ron_path)?;

    let binary_error = match fs::read(&bin_path) {
        Ok(bytes) => {
            match bincode_next::serde::decode_from_slice::<AssemblerState, _>(
                &bytes,
                config::standard(),
            ) {
                Ok((state, bytes_read))
                    if bytes_read == bytes.len() && state.has_supported_version() =>
                {
                    return Ok(Some(state));
                }
                Ok(_) => Some(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "unsupported or incomplete binary state",
                )),
                Err(error) => Some(invalid_data(error)),
            }
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(error),
    };

    match fs::read_to_string(&ron_path) {
        Ok(text) => {
            let state = ron::from_str::<AssemblerState>(&text).map_err(invalid_data)?;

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
        Err(error) if error.kind() == io::ErrorKind::NotFound => match binary_error {
            Some(error) => Err(error),
            None => Ok(None),
        },
        Err(error) => Err(error),
    }
}

pub(crate) fn store_state(state: &AssemblerState) -> io::Result<()> {
    let dir = state_dir(&state.project_root);

    reject_symlink(&state.project_root.join("prebuild"))?;
    reject_symlink(&dir)?;

    fs::create_dir_all(&dir)?;

    let ron_path = state_ron_path(&state.project_root);
    let bin_path = state_bin_path(&state.project_root);

    let pretty = PrettyConfig::new()
        .depth_limit(8)
        .separate_tuple_members(true)
        .enumerate_arrays(true);

    let ron_text = ron::ser::to_string_pretty(state, pretty).map_err(invalid_data)?;

    let bin_bytes =
        bincode_next::serde::encode_to_vec(state, config::standard()).map_err(invalid_data)?;

    write_if_changed(&ron_path, ron_text.as_bytes())?;
    write_if_changed(&bin_path, &bin_bytes)?;

    Ok(())
}

fn state_dir(project_root: &Path) -> PathBuf {
    project_root.join("prebuild").join(".assembler")
}

fn state_ron_path(project_root: &Path) -> PathBuf {
    state_dir(project_root).join("state.ron")
}

fn state_bin_path(project_root: &Path) -> PathBuf {
    state_dir(project_root).join("state.bin")
}

fn write_if_changed(path: &Path, bytes: &[u8]) -> io::Result<()> {
    reject_symlink(path)?;

    match fs::read(path) {
        Ok(existing) if existing == bytes => return Ok(()),
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }

    let parent = path.parent().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "state file has no parent directory",
        )
    })?;

    let mut temporary = tempfile::NamedTempFile::new_in(parent)?;

    if let Ok(metadata) = fs::metadata(path) {
        temporary
            .as_file()
            .set_permissions(metadata.permissions())?;
    }

    temporary.write_all(bytes)?;
    temporary.as_file().sync_all()?;
    temporary.persist(path).map_err(|error| error.error)?;

    Ok(())
}

fn reject_symlink(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("symbolic link in assembler state: {}", path.display()),
        )),
        Ok(_) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}
