use std::fs::File;
use std::path::{Path, PathBuf};

use local_share_core::ShareError;

/// Metadata needed by the website.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileMetadata {
    /// Whether the path is a regular file.
    pub is_file: bool,
    /// Whether the path is a directory.
    pub is_directory: bool,
    /// Size in bytes.
    pub size: u64,
}

/// One child of a directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirectoryItem {
    /// Display name.
    pub name: String,
    /// Absolute path.
    pub path: PathBuf,
    /// Whether the item is a directory.
    pub is_directory: bool,
    /// Size in bytes for files.
    pub size: Option<u64>,
}

/// Filesystem operations used by route handlers.
///
/// The trait lets tests run without a real disk.
pub trait FileSystem: Send + Sync {
    /// Read metadata for `path`.
    fn metadata(&self, path: &Path) -> Result<FileMetadata, ShareError>;

    /// Resolve symlinks and normalize `path`.
    fn canonicalize(&self, path: &Path) -> Result<PathBuf, ShareError>;

    /// List direct children of a directory.
    fn read_directory(&self, path: &Path) -> Result<Vec<DirectoryItem>, ShareError>;

    /// Open a file for streaming.
    fn open(&self, path: &Path) -> Result<File, ShareError>;
}

/// Real filesystem implementation.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemFileSystem;

impl FileSystem for SystemFileSystem {
    fn metadata(&self, path: &Path) -> Result<FileMetadata, ShareError> {
        let metadata = std::fs::metadata(path).map_err(|error| map_io(path, error))?;
        Ok(FileMetadata {
            is_file: metadata.is_file(),
            is_directory: metadata.is_dir(),
            size: metadata.len(),
        })
    }

    fn canonicalize(&self, path: &Path) -> Result<PathBuf, ShareError> {
        std::fs::canonicalize(path).map_err(|error| map_io(path, error))
    }

    fn read_directory(&self, path: &Path) -> Result<Vec<DirectoryItem>, ShareError> {
        let directory = std::fs::read_dir(path).map_err(|error| map_io(path, error))?;
        let mut items = Vec::new();

        for entry in directory {
            let entry = match entry {
                Ok(entry) => entry,
                Err(error) => {
                    tracing::warn!(error = %error, "could not read a directory entry");
                    continue;
                }
            };
            let item_path = entry.path();
            let metadata = match std::fs::metadata(&item_path) {
                Ok(metadata) => metadata,
                Err(error) => {
                    tracing::warn!(error = %error, "could not read entry metadata");
                    continue;
                }
            };
            if !metadata.is_file() && !metadata.is_dir() {
                continue;
            }
            items.push(DirectoryItem {
                name: entry.file_name().to_string_lossy().into_owned(),
                path: item_path,
                is_directory: metadata.is_dir(),
                size: metadata.is_file().then_some(metadata.len()),
            });
        }

        Ok(items)
    }

    fn open(&self, path: &Path) -> Result<File, ShareError> {
        File::open(path).map_err(|error| map_io(path, error))
    }
}

fn map_io(path: &Path, error: std::io::Error) -> ShareError {
    match error.kind() {
        std::io::ErrorKind::NotFound => ShareError::EntryNotFound {
            path: path.display().to_string(),
        },
        std::io::ErrorKind::PermissionDenied => ShareError::AccessDenied {
            path: path.display().to_string(),
        },
        _ => ShareError::Io {
            detail: format!("{}: {error}", path.display()),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_permission_denied_to_access_denied() {
        let error = map_io(
            Path::new("shared"),
            std::io::Error::from(std::io::ErrorKind::PermissionDenied),
        );
        assert!(matches!(error, ShareError::AccessDenied { .. }));
    }

    #[test]
    fn maps_missing_path_to_entry_not_found() {
        let error = map_io(
            Path::new("shared"),
            std::io::Error::from(std::io::ErrorKind::NotFound),
        );
        assert!(matches!(error, ShareError::EntryNotFound { .. }));
    }
}
