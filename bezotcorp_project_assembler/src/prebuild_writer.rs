use std::collections::BTreeSet;
use std::io;
use std::path::Path;

use bezotcorp_site_filesystem::{Directory, File, RelativePath, WriteOutcome};

use crate::assembler_state::AssemblerState;
use crate::confined_directory::reject_symbolic_links;
use crate::prebuild_output_path::PrebuildOutputPath;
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

/// Brings the prebuild in line with the new state. Each file is replaced
/// atomically, but the whole operation is not a transaction: a failure
/// midway leaves a mix of old and new outputs, which the next assembly
/// repairs because the state is stored last.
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

    let project = Directory::open(&new_state.project_root)?;

    validate_output_paths(&project, old_state, new_state, generated_files)?;

    let prebuild_path = RelativePath::new("prebuild")?;

    project.create_directories(&prebuild_path)?;

    let prebuild = project.open_directory(&prebuild_path)?;

    delete_removed_outputs(&prebuild, old_state, new_state, &mut result)?;
    materialize_source_files(&project, &prebuild, new_state, &mut result)?;
    materialize_generated_files(&prebuild, generated_files, &mut result)?;

    Ok(result)
}

fn materialize_source_files(
    project: &Directory,
    prebuild: &Directory,
    state: &AssemblerState,
    result: &mut PrebuildMaterialization,
) -> io::Result<()> {
    for output in &state.outputs {
        if output.source_path.starts_with(GENERATED_SOURCE_PREFIX) {
            continue;
        }

        let target = PrebuildOutputPath::new(Path::new(&output.path))?;
        let bytes = File::read(project, &RelativePath::new(&output.source_path)?)?;

        count_write(write_if_changed(prebuild, &target, &bytes)?, result);
    }

    Ok(())
}

fn materialize_generated_files(
    prebuild: &Directory,
    files: &[GeneratedFile],
    result: &mut PrebuildMaterialization,
) -> io::Result<()> {
    for file in files {
        let target = PrebuildOutputPath::new(&Path::new("prebuild").join(&file.relative_path))?;

        count_write(write_if_changed(prebuild, &target, &file.bytes)?, result);
    }

    Ok(())
}

fn delete_removed_outputs(
    prebuild: &Directory,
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
        if new_output_paths.contains(old_output.path.as_str()) {
            continue;
        }

        let target = PrebuildOutputPath::new(Path::new(&old_output.path))?;

        if prebuild.entry_kind(target.in_prebuild())?.is_none() {
            continue;
        }

        File::remove(prebuild, target.in_prebuild())?;
        result.deleted += 1;

        // The directories a deleted output leaves empty go too, up to
        // (excluding) the prebuild root.
        if let Some(parent) = target.in_prebuild().as_ref().parent()
            && !parent.as_os_str().is_empty()
        {
            prebuild.prune_empty_directories(&RelativePath::new(parent)?)?;
        }
    }

    Ok(())
}

fn write_if_changed(
    prebuild: &Directory,
    target: &PrebuildOutputPath,
    bytes: &[u8],
) -> io::Result<WriteOutcome> {
    if let Some(parent) = target.in_prebuild().as_ref().parent()
        && !parent.as_os_str().is_empty()
    {
        prebuild.create_directories(&RelativePath::new(parent)?)?;
    }

    Ok(File::replace_if_changed(
        prebuild,
        target.in_prebuild(),
        bytes,
    )?)
}

fn validate_output_paths(
    project: &Directory,
    old_state: Option<&AssemblerState>,
    new_state: &AssemblerState,
    generated_files: &[GeneratedFile],
) -> io::Result<()> {
    for state in old_state.into_iter().chain(std::iter::once(new_state)) {
        for output in &state.outputs {
            let path = PrebuildOutputPath::new(Path::new(&output.path))?;

            reject_symbolic_links(project, path.in_project(), "prebuild output")?;
        }
    }

    for file in generated_files {
        let path = PrebuildOutputPath::new(&Path::new("prebuild").join(&file.relative_path))?;

        reject_symbolic_links(project, path.in_project(), "prebuild output")?;
    }

    Ok(())
}

fn count_write(outcome: WriteOutcome, result: &mut PrebuildMaterialization) {
    match outcome {
        WriteOutcome::Written => result.written += 1,
        WriteOutcome::Unchanged => result.unchanged += 1,
    }
}
