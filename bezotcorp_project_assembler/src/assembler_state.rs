use std::path::PathBuf;

use bezotcorp_site_filesystem::Sha256Digest;
use serde::{Deserialize, Serialize};

use crate::input_file::InputFile;
use crate::input_role::InputRole;
use crate::output_file::OutputFile;
use crate::project_snapshot::ProjectSnapshot;
use crate::site_generator::{GENERATED_SOURCE_PREFIX, GeneratedFile};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct AssemblerState {
    version: u32,
    pub(crate) project_root: PathBuf,
    pub(crate) inputs: Vec<InputFile>,
    pub(crate) outputs: Vec<OutputFile>,
}

impl AssemblerState {
    /// Fingerprints are SHA-256 digests.
    const VERSION: u32 = 3;

    /// Fingerprints were FNV-1a hashes. A state of this version is only ever
    /// read, for the outputs it recorded: its fingerprints no longer compare
    /// equal to current ones, so everything is reprocessed once, and no
    /// output it listed can be left behind as obsolete. It is never written.
    const LEGACY_VERSION: u32 = 2;

    pub(crate) fn has_supported_version(&self) -> bool {
        self.version == Self::VERSION || self.version == Self::LEGACY_VERSION
    }

    pub(crate) fn from_snapshot(
        snapshot: &ProjectSnapshot,
        generated_files: &[GeneratedFile],
    ) -> Self {
        let inputs: Vec<InputFile> = snapshot
            .files
            .iter()
            .map(|file| InputFile {
                path: file.relative_path.clone(),
                size: file.size,
                hash: file.hash.clone(),
                role: InputRole::role_from_path(&file.relative_path),
            })
            .collect();

        let mut outputs: Vec<OutputFile> = inputs
            .iter()
            .filter_map(InputRole::output_from_input)
            .collect();

        outputs.extend(generated_files.iter().map(|file| OutputFile {
            path: format!("prebuild/{}", file.relative_path),
            source_path: format!("{GENERATED_SOURCE_PREFIX}{}", file.relative_path),
            source_hash: Sha256Digest::from_bytes(&file.bytes).to_string(),
        }));
        outputs.sort_by(|left, right| left.path.cmp(&right.path));

        Self {
            version: Self::VERSION,
            project_root: snapshot.project_root.clone(),
            inputs,
            outputs,
        }
    }
}
