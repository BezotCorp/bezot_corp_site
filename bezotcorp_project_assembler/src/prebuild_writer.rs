use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use bezotcorp_site_common::invalid_data;

use crate::assembler_state::AssemblerState;
use crate::site_generator::{GENERATED_SOURCE_PREFIX, GeneratedFile};

#[derive(Debug)]
pub(crate) struct PrebuildMaterialization {
    pub(crate) written: usize,
    pub(crate) unchanged: usize,
    pub(crate) deleted: usize,
}

impl PrebuildMaterialization {
    pub(crate) fn has_changes(&self) -> bool {
        self.written > 0 || self.deleted > 0
    }
}

pub(crate) fn materialize_prebuild_sources(
    old_state: Option<&AssemblerState>,
    new_state: &AssemblerState,
    generated_files: &[GeneratedFile],
) -> io::Result<PrebuildMaterialization> {
    let mut result = PrebuildMaterialization {
        written: 0,
        unchanged: 0,
        deleted: 0,
    };

    validate_output_paths(old_state, new_state, generated_files)?;

    delete_removed_outputs(old_state, new_state, &mut result)?;
    materialize_source_files(new_state, &mut result)?;
    materialize_generated_files(new_state, generated_files, &mut result)?;

    Ok(result)
}

fn materialize_source_files(
    state: &AssemblerState,
    result: &mut PrebuildMaterialization,
) -> io::Result<()> {
    for output in &state.outputs {
        if output.source_path.starts_with(GENERATED_SOURCE_PREFIX) {
            continue;
        }

        let source_path = state.project_root.join(&output.source_path);
        let target_path = confined_output(&state.project_root, Path::new(&output.path))?;
        let bytes = fs::read(&source_path)?;

        count_write(write_if_changed(&target_path, &bytes)?, result);
    }

    Ok(())
}

fn materialize_generated_files(
    state: &AssemblerState,
    files: &[GeneratedFile],
    result: &mut PrebuildMaterialization,
) -> io::Result<()> {
    for file in files {
        let relative_path = Path::new("prebuild").join(&file.relative_path);
        let target_path = confined_output(&state.project_root, &relative_path)?;
        count_write(write_if_changed(&target_path, &file.bytes)?, result);
    }

    Ok(())
}

fn delete_removed_outputs(
    old_state: Option<&AssemblerState>,
    new_state: &AssemblerState,
    result: &mut PrebuildMaterialization,
) -> io::Result<()> {
    let Some(old_state) = old_state else {
        return Ok(());
    };

    let new_output_paths: BTreeSet<&str> = new_state
        .outputs
        .iter()
        .map(|output| output.path.as_str())
        .collect();

    for old_output in &old_state.outputs {
        if !new_output_paths.contains(old_output.path.as_str()) {
            let path = confined_output(&new_state.project_root, Path::new(&old_output.path))?;

            if path.exists() {
                fs::remove_file(&path)?;
                result.deleted += 1;
                prune_empty_directories(&path, &new_state.project_root.join("prebuild"));
            }
        }
    }

    Ok(())
}

/// Removes the directories a deleted output leaves empty, up to (excluding)
/// the prebuild root.
fn prune_empty_directories(deleted_file: &Path, prebuild_root: &Path) {
    let mut directory = deleted_file.parent();

    while let Some(current) = directory {
        if current == prebuild_root
            || !current.starts_with(prebuild_root)
            || fs::remove_dir(current).is_err()
        {
            break;
        }

        directory = current.parent();
    }
}

fn write_if_changed(path: &Path, bytes: &[u8]) -> io::Result<bool> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }

    match fs::read(path) {
        Ok(existing) if existing == bytes => Ok(false),
        _ => {
            fs::write(path, bytes)?;
            Ok(true)
        }
    }
}

fn validate_output_paths(
    old_state: Option<&AssemblerState>,
    new_state: &AssemblerState,
    generated_files: &[GeneratedFile],
) -> io::Result<()> {
    for state in old_state.into_iter().chain(std::iter::once(new_state)) {
        for output in &state.outputs {
            confined_output(&new_state.project_root, Path::new(&output.path))?;
        }
    }

    for file in generated_files {
        let path = Path::new("prebuild").join(&file.relative_path);
        confined_output(&new_state.project_root, &path)?;
    }

    Ok(())
}

fn confined_output(project_root: &Path, relative_path: &Path) -> io::Result<PathBuf> {
    let relative_path = relative_path.strip_prefix("prebuild").map_err(|_| {
        invalid_data(format!(
            "output outside prebuild: {}",
            relative_path.display()
        ))
    })?;

    if relative_path.as_os_str().is_empty()
        || !relative_path
            .components()
            .all(|component| matches!(component, Component::Normal(_)))
    {
        return Err(invalid_data(format!(
            "invalid prebuild output: {}",
            relative_path.display()
        )));
    }

    let mut destination = project_root.join("prebuild");

    reject_symlink(&destination)?;

    for component in relative_path.components() {
        destination.push(component.as_os_str());
        reject_symlink(&destination)?;
    }

    Ok(destination)
}

fn reject_symlink(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => Err(invalid_data(format!(
            "symbolic link in prebuild output: {}",
            path.display()
        ))),
        Ok(_) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

fn count_write(written: bool, result: &mut PrebuildMaterialization) {
    if written {
        result.written += 1;
    } else {
        result.unchanged += 1;
    }
}
