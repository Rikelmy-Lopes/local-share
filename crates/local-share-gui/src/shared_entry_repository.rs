use std::path::Path;
use std::sync::{Arc, RwLock};

use local_share_core::domain::{normalize_path, path_equals, SharedEntry};
use local_share_core::ports::SharedEntryRepository;
use local_share_core::ShareError;

/// In-memory shared entry repository.
///
/// The same instance is injected into the core handlers and into the web server,
/// so the website reads the live entry list.
#[derive(Debug, Clone, Default)]
pub struct InMemorySharedEntryRepository {
    entries: Arc<RwLock<Vec<SharedEntry>>>,
}

impl InMemorySharedEntryRepository {
    /// Create an empty repository.
    pub fn new() -> Self {
        Self::default()
    }

    fn read(&self) -> std::sync::RwLockReadGuard<'_, Vec<SharedEntry>> {
        self.entries
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn write(&self) -> std::sync::RwLockWriteGuard<'_, Vec<SharedEntry>> {
        self.entries
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl SharedEntryRepository for InMemorySharedEntryRepository {
    fn add(&self, path: &Path) -> Result<(), ShareError> {
        let path = normalize_path(path)?;
        if self
            .read()
            .iter()
            .any(|entry| same_path(entry.path(), &path))
        {
            return Ok(());
        }

        let metadata = std::fs::metadata(&path).map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                ShareError::EntryNotFound {
                    path: path.display().to_string(),
                }
            } else if error.kind() == std::io::ErrorKind::PermissionDenied {
                ShareError::AccessDenied {
                    path: path.display().to_string(),
                }
            } else {
                ShareError::Io {
                    detail: format!("{}: {error}", path.display()),
                }
            }
        })?;

        let entry = if metadata.is_file() {
            SharedEntry::file(path, metadata.len())?
        } else if metadata.is_dir() {
            SharedEntry::folder(path)?
        } else {
            return Err(ShareError::InvalidPath {
                detail: format!("not a file or folder: {}", path.display()),
            });
        };

        self.write().push(entry);
        Ok(())
    }

    fn remove(&self, path: &Path) -> Result<(), ShareError> {
        let path = normalize_path(path)?;
        let mut entries = self.write();
        let before = entries.len();
        entries.retain(|entry| !same_path(entry.path(), &path));
        if entries.len() == before {
            return Err(ShareError::EntryNotFound {
                path: path.display().to_string(),
            });
        }
        Ok(())
    }

    fn clear(&self) -> Result<(), ShareError> {
        self.write().clear();
        Ok(())
    }

    fn list(&self) -> Vec<SharedEntry> {
        self.read().clone()
    }
}

fn same_path(left: &Path, right: &Path) -> bool {
    path_equals(left, right)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn compares_paths_following_os_rules() {
        let left = if cfg!(windows) {
            PathBuf::from(r"C:\Share\File.txt")
        } else {
            PathBuf::from("/share/file.txt")
        };
        let right = if cfg!(windows) {
            PathBuf::from(r"c:\share\file.txt")
        } else {
            PathBuf::from("/share/file.txt")
        };
        let expected = cfg!(windows);
        assert_eq!(same_path(&left, &right), expected);
    }
}
