use std::path::{Component, Path, PathBuf};

use crate::error::ShareError;

/// Kind of a shared entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SharedEntryKind {
    /// A regular file.
    File,
    /// A folder and its whole subtree.
    Folder,
}

/// A file or folder shared on the local network.
///
/// The absolute path is the identity. The size applies to files only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedEntry {
    name: String,
    path: PathBuf,
    kind: SharedEntryKind,
    size: Option<u64>,
}

impl SharedEntry {
    /// Create a shared file entry.
    pub fn file(path: PathBuf, size: u64) -> Result<Self, ShareError> {
        Self::new(path, SharedEntryKind::File, Some(size))
    }

    /// Create a shared folder entry.
    pub fn folder(path: PathBuf) -> Result<Self, ShareError> {
        Self::new(path, SharedEntryKind::Folder, None)
    }

    /// Create an entry from a normalized absolute path.
    pub fn new(
        path: PathBuf,
        kind: SharedEntryKind,
        size: Option<u64>,
    ) -> Result<Self, ShareError> {
        let path = normalize_path(&path)?;
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| path.to_string_lossy().into_owned());

        Ok(Self {
            name,
            path,
            kind,
            size,
        })
    }

    /// Display name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Normalized absolute path. This is the identity.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Entry kind.
    pub fn kind(&self) -> SharedEntryKind {
        self.kind
    }

    /// File size in bytes. `None` for folders.
    pub fn size(&self) -> Option<u64> {
        self.size
    }
}

/// Normalize an absolute path lexically.
///
/// Removes `.` components and resolves `..` without touching the disk.
/// Relative paths and paths that escape the root are rejected.
pub fn normalize_path(path: &Path) -> Result<PathBuf, ShareError> {
    if !path.is_absolute() {
        return Err(ShareError::InvalidPath {
            detail: format!("path is not absolute: {}", path.display()),
        });
    }

    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Prefix(prefix) => {
                #[cfg(target_os = "windows")]
                normalized.push(normalize_windows_prefix(prefix.as_os_str()));
                #[cfg(not(target_os = "windows"))]
                normalized.push(prefix.as_os_str());
            }
            Component::RootDir => normalized.push(std::path::MAIN_SEPARATOR_STR),
            Component::CurDir => {}
            Component::ParentDir => {
                if !normalized.pop() {
                    return Err(ShareError::InvalidPath {
                        detail: format!("path escapes the root: {}", path.display()),
                    });
                }
            }
            Component::Normal(part) => normalized.push(part),
        }
    }

    if !normalized.is_absolute() {
        return Err(ShareError::InvalidPath {
            detail: format!("path is not absolute: {}", path.display()),
        });
    }
    Ok(normalized)
}

/// Normalize a Windows path prefix to the form users type.
///
/// `\\?\C:` and `C:` name the same location. The verbatim form is removed so a
/// shared entry and a request path compare equal.
#[cfg(target_os = "windows")]
fn normalize_windows_prefix(prefix: &std::ffi::OsStr) -> String {
    let text = prefix.to_string_lossy().replace('/', "\\");
    match text.strip_prefix(r"\\?\") {
        Some(rest) => match rest.strip_prefix("UNC\\") {
            Some(share) => format!(r"\\{share}"),
            None => rest.to_owned(),
        },
        None => text,
    }
}

/// Remove `parent` from the start of `child` under the operating system path
/// rules and return the remaining relative path.
pub fn strip_path_prefix(parent: &Path, child: &Path) -> Option<PathBuf> {
    let mut child_components = child.components();
    for parent_component in parent.components() {
        let child_component = child_components.next()?;
        if !components_equal(parent_component, child_component) {
            return None;
        }
    }
    Some(child_components.as_path().to_path_buf())
}

/// Check that two paths point to the same location under the operating system
/// path rules.
pub fn path_equals(left: &Path, right: &Path) -> bool {
    path_starts_with(left, right) && path_starts_with(right, left)
}

/// Check that `child` is `parent` or a descendant of `parent`.
///
/// The comparison follows the operating system path rules. Windows paths are
/// compared case-insensitively, component by component. Other platforms compare
/// the exact bytes.
pub fn path_starts_with(parent: &Path, child: &Path) -> bool {
    if !cfg!(windows) {
        return child.starts_with(parent);
    }

    let mut parent_components = parent.components();
    for child_component in child.components() {
        let Some(parent_component) = parent_components.next() else {
            return true;
        };
        if !components_equal(parent_component, child_component) {
            return false;
        }
    }
    parent_components.next().is_none()
}

fn components_equal(left: Component<'_>, right: Component<'_>) -> bool {
    if !cfg!(windows) {
        return left == right;
    }

    left.as_os_str()
        .to_string_lossy()
        .eq_ignore_ascii_case(&right.as_os_str().to_string_lossy())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_relative_paths() {
        let result = normalize_path(Path::new("relative/file.txt"));
        assert!(matches!(result, Err(ShareError::InvalidPath { .. })));
    }

    #[test]
    fn resolves_dot_and_dot_dot_components() {
        let path = if cfg!(windows) {
            Path::new(r"C:\share\folder\..\file.txt")
        } else {
            Path::new("/share/folder/../file.txt")
        };
        let normalized = normalize_path(path).expect("valid path");
        let expected = if cfg!(windows) {
            PathBuf::from(r"C:\share\file.txt")
        } else {
            PathBuf::from("/share/file.txt")
        };
        assert_eq!(normalized, expected);
    }

    #[test]
    fn shared_entry_uses_normalized_path_as_identity() {
        let path = if cfg!(windows) {
            PathBuf::from(r"C:\share\folder\..\file.txt")
        } else {
            PathBuf::from("/share/folder/../file.txt")
        };
        let entry = SharedEntry::file(path, 10).expect("valid entry");
        assert!(entry.path().ends_with("file.txt"));
        assert_eq!(entry.name(), "file.txt");
        assert_eq!(entry.size(), Some(10));
    }

    #[test]
    fn path_starts_with_matches_whole_components() {
        let base = if cfg!(windows) {
            PathBuf::from(r"C:\share")
        } else {
            PathBuf::from("/share")
        };
        let parent = base.join("folder");

        assert!(path_starts_with(&parent, &parent));
        assert!(path_starts_with(&parent, &parent.join("file.txt")));
        assert!(!path_starts_with(&parent, &base.join("folder-other")));
    }

    #[test]
    fn path_starts_with_follows_os_case_rules() {
        let parent = if cfg!(windows) {
            PathBuf::from(r"C:\share")
        } else {
            PathBuf::from("/share")
        };
        let child = if cfg!(windows) {
            PathBuf::from(r"c:\SHARE\folder")
        } else {
            PathBuf::from("/SHARE/folder")
        };

        assert_eq!(path_starts_with(&parent, &child), cfg!(windows));
    }

    #[test]
    fn path_equals_follows_os_case_rules() {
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
        let different = if cfg!(windows) {
            PathBuf::from(r"c:\share\other.txt")
        } else {
            PathBuf::from("/share/other.txt")
        };

        assert_eq!(path_equals(&left, &right), cfg!(windows));
        assert!(!path_equals(&left, &different));
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn normalizes_forward_slash_paths() {
        let path =
            normalize_path(Path::new("C:/Users/SI30/Coding/Javascript")).expect("valid path");
        assert_eq!(path, PathBuf::from(r"C:\Users\SI30\Coding\Javascript"));
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn normalizes_verbatim_and_forward_slash_paths() {
        let backslash = normalize_path(Path::new(r"\\?\C:\Users\SI30")).expect("valid path");
        let forward = normalize_path(Path::new("//?/C:/Users/SI30")).expect("valid path");
        assert_eq!(backslash, forward);
        assert_eq!(backslash, PathBuf::from(r"C:\Users\SI30"));
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn verbatim_shared_entry_matches_a_plain_request_path() {
        let entry =
            normalize_path(Path::new(r"\\?\C:\Users\SI30\Coding\Javascript")).expect("valid path");
        let requested =
            normalize_path(Path::new("C:/Users/SI30/Coding/Javascript")).expect("valid path");
        assert!(path_equals(&entry, &requested));
    }

    #[test]
    fn strip_path_prefix_returns_the_relative_path() {
        let parent = if cfg!(windows) {
            PathBuf::from(r"C:\share")
        } else {
            PathBuf::from("/share")
        };
        let child = if cfg!(windows) {
            PathBuf::from(r"c:\SHARE\folder\file.txt")
        } else {
            PathBuf::from("/share/folder/file.txt")
        };
        let unrelated = if cfg!(windows) {
            PathBuf::from(r"C:\other\file.txt")
        } else {
            PathBuf::from("/other/file.txt")
        };

        let relative = strip_path_prefix(&parent, &child);
        if cfg!(windows) {
            assert_eq!(relative, Some(PathBuf::from(r"folder\file.txt")));
        } else {
            assert_eq!(relative, Some(PathBuf::from("folder/file.txt")));
        }
        assert_eq!(strip_path_prefix(&parent, &unrelated), None);
        assert_eq!(strip_path_prefix(&child, &parent), None);
    }
}
