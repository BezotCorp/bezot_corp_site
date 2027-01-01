use std::io;
use std::path::{Path, PathBuf};

use bezotcorp_site_common::invalid_input;
use bezotcorp_site_filesystem::{
    Directory, Error, File, RelativePath, UnsupportedEntryPolicy, open_file_location,
};
use serde::Serialize;

const ALLOWED_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "svg"];

#[derive(Debug, Serialize)]
pub(crate) struct MediaAsset {
    pub(crate) name: String,
    #[serde(rename = "publicPath")]
    pub(crate) public_path: String,
    #[serde(rename = "sizeBytes")]
    pub(crate) size_bytes: u64,
}

fn media_dir(project_root: &Path) -> PathBuf {
    project_root.join("public/media")
}

pub(crate) fn list_media_assets(project_root: &Path) -> io::Result<Vec<MediaAsset>> {
    let media = match Directory::open(media_dir(project_root)) {
        Ok(media) => media,
        Err(Error::Io(error)) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(Vec::new());
        }
        Err(error) => return Err(error.into()),
    };

    // Only the files directly in the media directory are assets.
    let files = media.files_with_policy(
        |path| path.as_ref().components().count() == 1,
        UnsupportedEntryPolicy::Skip,
    )?;
    let mut assets = Vec::new();

    for file in files {
        let name = file.file_name().to_string_lossy().to_string();

        assets.push(MediaAsset {
            public_path: format!("/media/{name}"),
            size_bytes: File::size(&media, &file)?,
            name,
        });
    }

    assets.sort_by(|left, right| left.name.cmp(&right.name));
    Ok(assets)
}

/// Copies `source_path` into `site/public/media`, sanitizing the file name so
/// it is safe to serve as a public URL segment and never overwriting an
/// existing asset — a colliding name gets a numeric suffix instead. The copy
/// is published only once complete, and an asset created concurrently under
/// the same name is never replaced.
pub(crate) fn upload_media_asset(
    project_root: &Path,
    source_path: &Path,
) -> io::Result<MediaAsset> {
    let extension = source_path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_lowercase)
        .ok_or_else(|| invalid_input("file has no extension; expected an image file"))?;

    if !ALLOWED_EXTENSIONS.contains(&extension.as_str()) {
        return Err(invalid_input(format!(
            "unsupported extension \".{extension}\"; expected one of {}",
            ALLOWED_EXTENSIONS.join(", ")
        )));
    }

    let stem = source_path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .ok_or_else(|| invalid_input("file has no usable name"))?;
    let sanitized_stem = sanitize_stem(stem);

    let media_path = RelativePath::new("public/media")?;
    let project = Directory::open(project_root)?;

    project.create_directories(&media_path)?;

    let media = project.open_directory(&media_path)?;
    let (source_directory, source_name) = open_file_location(source_path)?;

    let mut suffix = 0u32;

    loop {
        let name = if suffix == 0 {
            format!("{sanitized_stem}.{extension}")
        } else {
            format!("{sanitized_stem}-{suffix}.{extension}")
        };

        match File::copy_new(
            &source_directory,
            &source_name,
            &media,
            &RelativePath::new(&name)?,
        ) {
            Ok(size_bytes) => {
                return Ok(MediaAsset {
                    public_path: format!("/media/{name}"),
                    size_bytes,
                    name,
                });
            }
            Err(Error::Io(error)) if error.kind() == io::ErrorKind::AlreadyExists => {
                suffix += 1;
            }
            Err(error) => return Err(error.into()),
        }
    }
}

fn sanitize_stem(stem: &str) -> String {
    let mut sanitized = String::with_capacity(stem.len());
    let mut previous_was_dash = false;

    for ch in stem.to_lowercase().chars() {
        let normalized = if ch.is_ascii_alphanumeric() {
            Some(ch)
        } else {
            None
        };

        match normalized {
            Some(ch) => {
                sanitized.push(ch);
                previous_was_dash = false;
            }
            None if !previous_was_dash && !sanitized.is_empty() => {
                sanitized.push('-');
                previous_was_dash = true;
            }
            None => {}
        }
    }

    let trimmed = sanitized.trim_end_matches('-').to_string();
    if trimmed.is_empty() {
        "media".to_string()
    } else {
        trimmed
    }
}

#[cfg(test)]
#[path = "tests/media_asset.rs"]
mod tests;
