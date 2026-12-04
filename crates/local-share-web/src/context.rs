use std::path::PathBuf;
use std::sync::Arc;

use local_share_core::domain::{path_equals, path_starts_with, SharedEntry, SharedEntryKind};
use local_share_core::i18n::Translator;
use local_share_core::ports::SharedEntryRepository;

use crate::filesystem::{FileSystem, SystemFileSystem};

/// Data shared by all route handlers.
pub struct WebContext {
    pub(crate) entries: Arc<dyn SharedEntryRepository>,
    pub(crate) translator: Arc<Translator>,
    pub(crate) filesystem: Arc<dyn FileSystem>,
}

impl WebContext {
    /// Create a context with the real filesystem.
    pub fn new(entries: Arc<dyn SharedEntryRepository>, translator: Arc<Translator>) -> Self {
        Self {
            entries,
            translator,
            filesystem: Arc::new(SystemFileSystem),
        }
    }

    #[cfg(test)]
    pub(crate) fn with_filesystem(
        entries: Arc<dyn SharedEntryRepository>,
        translator: Arc<Translator>,
        filesystem: Arc<dyn FileSystem>,
    ) -> Self {
        Self {
            entries,
            translator,
            filesystem,
        }
    }
}

/// A request path that has been checked against the shared entries.
#[derive(Debug, Clone)]
pub struct ValidatedPath {
    /// Shared entry that contains the requested path.
    pub entry: SharedEntry,
    /// Normalized requested path.
    pub path: PathBuf,
    /// Requested path after symlink resolution.
    pub canonical_path: PathBuf,
}

/// Check a request path against the shared entries before any disk access.
pub fn validate(
    entries: &[SharedEntry],
    filesystem: &dyn FileSystem,
    raw_path: &str,
) -> Result<ValidatedPath, local_share_core::ShareError> {
    let requested = local_share_core::domain::normalize_path(&PathBuf::from(raw_path))?;

    let entry = entries
        .iter()
        .filter(|entry| {
            let entry_path = entry.path();
            let inside_folder =
                entry.kind() == SharedEntryKind::Folder && path_starts_with(entry_path, &requested);
            path_equals(entry_path, &requested) || inside_folder
        })
        .max_by_key(|entry| entry.path().components().count())
        .ok_or_else(|| local_share_core::ShareError::EntryNotFound {
            path: raw_path.to_owned(),
        })?;

    let canonical_entry = filesystem.canonicalize(entry.path())?;
    let canonical_requested = filesystem.canonicalize(&requested)?;

    let allowed = match entry.kind() {
        SharedEntryKind::File => path_equals(&canonical_entry, &canonical_requested),
        SharedEntryKind::Folder => path_starts_with(&canonical_entry, &canonical_requested),
    };
    if !allowed {
        return Err(local_share_core::ShareError::InvalidPath {
            detail: format!("path escapes shared entry: {}", requested.display()),
        });
    }

    Ok(ValidatedPath {
        entry: entry.clone(),
        path: requested,
        canonical_path: canonical_requested,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::fs::File;
    use std::path::Path;

    use local_share_core::error::ShareError;
    use local_share_core::i18n::Locale;

    use super::*;
    use crate::filesystem::{DirectoryItem, FileMetadata};

    struct FakeFileSystem {
        canonical: HashMap<PathBuf, PathBuf>,
        directories: Vec<PathBuf>,
    }

    impl FileSystem for FakeFileSystem {
        fn metadata(&self, path: &Path) -> Result<FileMetadata, ShareError> {
            Ok(FileMetadata {
                is_file: !self.directories.contains(&path.to_path_buf()),
                is_directory: self.directories.contains(&path.to_path_buf()),
                size: 10,
            })
        }

        fn canonicalize(&self, path: &Path) -> Result<PathBuf, ShareError> {
            self.canonical
                .get(path)
                .cloned()
                .ok_or_else(|| ShareError::EntryNotFound {
                    path: path.display().to_string(),
                })
        }

        fn read_directory(&self, _path: &Path) -> Result<Vec<DirectoryItem>, ShareError> {
            Ok(Vec::new())
        }

        fn open(&self, _path: &Path) -> Result<File, ShareError> {
            Err(ShareError::Internal {
                detail: "not available in fake".to_owned(),
            })
        }
    }

    fn root() -> PathBuf {
        if cfg!(windows) {
            PathBuf::from(r"C:\share")
        } else {
            PathBuf::from("/share")
        }
    }

    fn child(name: &str) -> PathBuf {
        root().join(name)
    }

    fn fake_filesystem() -> FakeFileSystem {
        let mut canonical = HashMap::new();
        canonical.insert(root(), root());
        canonical.insert(child("file.txt"), child("file.txt"));
        canonical.insert(child("folder"), child("folder"));
        canonical.insert(
            child("folder").join("inner.txt"),
            child("folder").join("inner.txt"),
        );
        FakeFileSystem {
            canonical,
            directories: vec![root(), child("folder")],
        }
    }

    fn entries() -> Vec<SharedEntry> {
        vec![SharedEntry::folder(root()).expect("valid entry")]
    }

    #[test]
    fn accepts_a_shared_folder() {
        let result = validate(
            &entries(),
            &fake_filesystem(),
            &root().display().to_string(),
        );
        assert!(result.is_ok());
    }

    #[test]
    fn accepts_a_descendant() {
        let path = child("folder").join("inner.txt");
        let result = validate(&entries(), &fake_filesystem(), &path.display().to_string());
        assert!(result.is_ok());
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn accepts_a_case_variant_of_a_shared_folder() {
        let variant = PathBuf::from(r"c:\SHARE");
        let mut filesystem = fake_filesystem();
        filesystem.canonical.insert(variant.clone(), root());

        let result = validate(&entries(), &filesystem, &variant.display().to_string());
        assert!(result.is_ok());
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn accepts_a_case_variant_of_a_shared_file() {
        let variant = PathBuf::from(r"c:\SHARE\FILE.TXT");
        let mut filesystem = fake_filesystem();
        filesystem
            .canonical
            .insert(variant.clone(), child("file.txt"));
        let entries = vec![SharedEntry::file(child("file.txt"), 10).expect("valid file")];

        let result = validate(&entries, &filesystem, &variant.display().to_string());
        assert!(result.is_ok());
    }

    #[test]
    fn rejects_a_path_outside_the_shared_entries() {
        let outside = if cfg!(windows) {
            PathBuf::from(r"C:\other\file.txt")
        } else {
            PathBuf::from("/other/file.txt")
        };
        let result = validate(
            &entries(),
            &fake_filesystem(),
            &outside.display().to_string(),
        );
        assert!(matches!(result, Err(ShareError::EntryNotFound { .. })));
    }

    #[test]
    fn rejects_a_symlink_that_escapes_the_folder() {
        let mut filesystem = fake_filesystem();
        let outside = if cfg!(windows) {
            PathBuf::from(r"C:\other\secret.txt")
        } else {
            PathBuf::from("/other/secret.txt")
        };
        filesystem
            .canonical
            .insert(child("link.txt"), outside.clone());
        let result = validate(
            &entries(),
            &filesystem,
            &child("link.txt").display().to_string(),
        );
        assert!(matches!(result, Err(ShareError::InvalidPath { .. })));
    }

    #[test]
    fn translator_is_not_needed_for_validation() {
        let translator = Translator::new(Locale::En);
        assert_eq!(translator.locale(), Locale::En);
    }
}
