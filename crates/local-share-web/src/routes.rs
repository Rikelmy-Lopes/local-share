use std::fs::File;
use std::path::Path;

use axum::http::StatusCode;
use local_share_core::domain::{path_starts_with, SharedEntry, SharedEntryKind};
use local_share_core::error::ShareError;
use serde_json::{json, Value};

use crate::context::{validate, ValidatedPath, WebContext};
use crate::filesystem::{DirectoryItem, FileMetadata};
use crate::pages;

/// A complete HTTP page ready to send.
pub(crate) struct Page {
    pub status: StatusCode,
    pub content_type: &'static str,
    pub body: String,
}

impl Page {
    fn html(status: StatusCode, body: String) -> Self {
        Self {
            status,
            content_type: "text/html; charset=utf-8",
            body,
        }
    }

    fn json(body: String) -> Self {
        Self {
            status: StatusCode::OK,
            content_type: "application/json; charset=utf-8",
            body,
        }
    }
}

/// A validated file ready to stream.
pub(crate) struct Download {
    pub file: File,
    pub name: String,
    pub size: u64,
}

/// Build the root page.
pub(crate) fn root(context: &WebContext) -> Page {
    let entries = context.entries.list();
    Page::html(StatusCode::OK, pages::root(&context.translator, &entries))
}

/// Build the JSON shared entry list.
pub(crate) fn entries_json(context: &WebContext) -> Page {
    let entries = context
        .entries
        .list()
        .iter()
        .map(entry_json)
        .collect::<Vec<_>>();
    Page::json(Value::Array(entries).to_string())
}

/// Build a folder page.
pub(crate) fn browse(context: &WebContext, raw_path: &str) -> Result<Page, ShareError> {
    let (validated, items) = load_folder(context, raw_path)?;
    Ok(Page::html(
        StatusCode::OK,
        pages::browse(&context.translator, &validated, &items),
    ))
}

/// Build the JSON folder listing.
pub(crate) fn browse_json(context: &WebContext, raw_path: &str) -> Result<Page, ShareError> {
    let (validated, items) = load_folder(context, raw_path)?;
    let items = items.iter().map(item_json).collect::<Vec<_>>();
    let value = json!({
        "path": validated.path.to_string_lossy(),
        "items": items,
    });
    Ok(Page::json(value.to_string()))
}

/// Validate and open a file for download.
pub(crate) fn download(context: &WebContext, raw_path: &str) -> Result<Download, ShareError> {
    let (validated, metadata) = resolve_download(context, raw_path)?;
    let file = context.filesystem.open(&validated.canonical_path)?;
    let name = validated
        .path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "download".to_owned());

    Ok(Download {
        file,
        name,
        size: metadata.size,
    })
}

/// Render an error page.
pub(crate) fn error_page(context: &WebContext, error: &ShareError) -> Page {
    Page::html(status_for(error), pages::error(&context.translator, error))
}

/// HTTP status for a domain error.
pub(crate) fn status_for(error: &ShareError) -> StatusCode {
    match error {
        ShareError::EntryNotFound { .. } | ShareError::InvalidPath { .. } => StatusCode::NOT_FOUND,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

fn resolve_download(
    context: &WebContext,
    raw_path: &str,
) -> Result<(ValidatedPath, FileMetadata), ShareError> {
    let entries = context.entries.list();
    let validated = validate(&entries, context.filesystem.as_ref(), raw_path)?;
    let metadata = context.filesystem.metadata(&validated.canonical_path)?;
    if !metadata.is_file {
        return Err(ShareError::EntryNotFound {
            path: raw_path.to_owned(),
        });
    }
    Ok((validated, metadata))
}

fn load_folder(
    context: &WebContext,
    raw_path: &str,
) -> Result<(ValidatedPath, Vec<DirectoryItem>), ShareError> {
    let entries = context.entries.list();
    let validated = validate(&entries, context.filesystem.as_ref(), raw_path)?;
    let metadata = context.filesystem.metadata(&validated.canonical_path)?;
    if !metadata.is_directory {
        return Err(ShareError::InvalidPath {
            detail: format!("not a folder: {}", validated.path.display()),
        });
    }

    let mut items = context
        .filesystem
        .read_directory(&validated.path)?
        .into_iter()
        .filter(|item| is_inside(context, &validated.canonical_path, &item.path))
        .collect::<Vec<_>>();
    items.sort_by(|left, right| {
        right
            .is_directory
            .cmp(&left.is_directory)
            .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
    });
    Ok((validated, items))
}

fn is_inside(context: &WebContext, root: &Path, path: &Path) -> bool {
    match context.filesystem.canonicalize(path) {
        Ok(canonical) => path_starts_with(root, &canonical),
        Err(error) => {
            tracing::warn!(error = %error, "skipping an unresolved directory item");
            false
        }
    }
}

fn entry_json(entry: &SharedEntry) -> Value {
    json!({
        "name": entry.name(),
        "path": entry.path().to_string_lossy(),
        "kind": kind_name(entry.kind()),
        "size": entry.size(),
    })
}

fn item_json(item: &DirectoryItem) -> Value {
    json!({
        "name": item.name,
        "path": item.path.to_string_lossy(),
        "kind": if item.is_directory { "folder" } else { "file" },
        "size": item.size,
    })
}

fn kind_name(kind: SharedEntryKind) -> &'static str {
    match kind {
        SharedEntryKind::File => "file",
        SharedEntryKind::Folder => "folder",
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use local_share_core::i18n::{Locale, Translator};
    use local_share_core::ports::SharedEntryRepository;

    use super::*;
    use crate::filesystem::FileSystem;

    const EN: &str = include_str!("../../../locales/en.json");

    #[derive(Default)]
    struct FakeEntries {
        entries: Mutex<Vec<SharedEntry>>,
    }

    impl SharedEntryRepository for FakeEntries {
        fn add(&self, path: &Path) -> Result<(), ShareError> {
            self.entries
                .lock()
                .expect("lock")
                .push(SharedEntry::file(path.to_path_buf(), 10)?);
            Ok(())
        }

        fn remove(&self, _path: &Path) -> Result<(), ShareError> {
            Ok(())
        }

        fn clear(&self) -> Result<(), ShareError> {
            self.entries.lock().expect("lock").clear();
            Ok(())
        }

        fn list(&self) -> Vec<SharedEntry> {
            self.entries.lock().expect("lock").clone()
        }
    }

    struct FakeFileSystem {
        canonical: HashMap<std::path::PathBuf, std::path::PathBuf>,
        directories: HashMap<std::path::PathBuf, Vec<DirectoryItem>>,
        files: HashMap<std::path::PathBuf, u64>,
    }

    impl FileSystem for FakeFileSystem {
        fn metadata(&self, path: &Path) -> Result<FileMetadata, ShareError> {
            if let Some(size) = self.files.get(path) {
                return Ok(FileMetadata {
                    is_file: true,
                    is_directory: false,
                    size: *size,
                });
            }
            if self.directories.contains_key(path) {
                return Ok(FileMetadata {
                    is_file: false,
                    is_directory: true,
                    size: 0,
                });
            }
            Err(ShareError::EntryNotFound {
                path: path.display().to_string(),
            })
        }

        fn canonicalize(&self, path: &Path) -> Result<std::path::PathBuf, ShareError> {
            self.canonical
                .get(path)
                .cloned()
                .ok_or_else(|| ShareError::EntryNotFound {
                    path: path.display().to_string(),
                })
        }

        fn read_directory(&self, path: &Path) -> Result<Vec<DirectoryItem>, ShareError> {
            Ok(self.directories.get(path).cloned().unwrap_or_default())
        }

        fn open(&self, _path: &Path) -> Result<File, ShareError> {
            Err(ShareError::Internal {
                detail: "not available in fake".to_owned(),
            })
        }
    }

    fn root_path() -> std::path::PathBuf {
        if cfg!(windows) {
            std::path::PathBuf::from(r"C:\share")
        } else {
            std::path::PathBuf::from("/share")
        }
    }

    fn translator() -> Translator {
        Translator::from_json(Locale::En, &[(Locale::En, EN)]).expect("valid en.json")
    }

    fn context() -> WebContext {
        let root = root_path();
        let file = root.join("file.txt");
        let folder = root.join("folder");
        let inner = folder.join("inner.txt");

        let entries = std::sync::Arc::new(FakeEntries::default());
        entries
            .entries
            .lock()
            .expect("lock")
            .push(SharedEntry::folder(root.clone()).expect("valid folder"));
        entries
            .entries
            .lock()
            .expect("lock")
            .push(SharedEntry::file(file.clone(), 10).expect("valid file"));

        let mut canonical = HashMap::new();
        for path in [&root, &file, &folder, &inner] {
            canonical.insert(path.clone(), path.clone());
        }

        let mut directories = HashMap::new();
        directories.insert(
            root.clone(),
            vec![
                DirectoryItem {
                    name: "file.txt".to_owned(),
                    path: file.clone(),
                    is_directory: false,
                    size: Some(10),
                },
                DirectoryItem {
                    name: "folder".to_owned(),
                    path: folder.clone(),
                    is_directory: true,
                    size: None,
                },
            ],
        );
        directories.insert(
            folder.clone(),
            vec![inner.clone()]
                .into_iter()
                .map(|path| DirectoryItem {
                    name: "inner.txt".to_owned(),
                    path,
                    is_directory: false,
                    size: Some(5),
                })
                .collect(),
        );

        let mut files = HashMap::new();
        files.insert(file, 10);
        files.insert(inner, 5);

        WebContext::with_filesystem(
            entries,
            std::sync::Arc::new(translator()),
            std::sync::Arc::new(FakeFileSystem {
                canonical,
                directories,
                files,
            }),
        )
    }

    #[test]
    fn root_page_lists_entries() {
        let context = context();
        let page = root(&context);
        assert_eq!(page.status, StatusCode::OK);
        assert!(page.body.contains("file.txt"));
    }

    #[test]
    fn entries_json_has_entries() {
        let context = context();
        let page = entries_json(&context);
        assert!(page.body.contains("\"kind\":\"folder\""));
    }

    #[test]
    fn browse_lists_sorted_items() {
        let context = context();
        let page = browse(&context, &root_path().display().to_string()).expect("browse works");
        let folder_position = page.body.find("folder").expect("folder shown");
        let file_position = page.body.find("file.txt").expect("file shown");
        assert!(folder_position < file_position);
    }

    #[test]
    fn browse_json_lists_items() {
        let context = context();
        let page = browse_json(&context, &root_path().display().to_string()).expect("browse works");
        assert!(page.body.contains("\"inner.txt\"") || page.body.contains("file.txt"));
    }

    #[test]
    fn browse_uses_requested_paths_for_child_links() {
        let root = root_path();
        let requested_child = root.join("folder");
        let canonical_root = if cfg!(windows) {
            std::path::PathBuf::from(r"\\?\C:\share")
        } else {
            std::path::PathBuf::from("/canonical/share")
        };
        let canonical_child = canonical_root.join("folder");

        let entries = std::sync::Arc::new(FakeEntries::default());
        entries
            .entries
            .lock()
            .expect("lock")
            .push(SharedEntry::folder(root.clone()).expect("valid folder"));

        let mut canonical = HashMap::new();
        canonical.insert(root.clone(), canonical_root.clone());
        canonical.insert(requested_child.clone(), canonical_child.clone());
        canonical.insert(canonical_child.clone(), canonical_child.clone());

        let mut directories = HashMap::new();
        directories.insert(
            root.clone(),
            vec![DirectoryItem {
                name: "folder".to_owned(),
                path: requested_child.clone(),
                is_directory: true,
                size: None,
            }],
        );
        directories.insert(
            canonical_root,
            vec![DirectoryItem {
                name: "folder".to_owned(),
                path: canonical_child.clone(),
                is_directory: true,
                size: None,
            }],
        );

        let context = WebContext::with_filesystem(
            entries,
            std::sync::Arc::new(translator()),
            std::sync::Arc::new(FakeFileSystem {
                canonical,
                directories,
                files: HashMap::new(),
            }),
        );

        let page = browse(&context, &root.display().to_string()).expect("browse works");
        assert!(page.body.contains(&pages::encode_path(&requested_child)));
        assert!(!page.body.contains(&pages::encode_path(&canonical_child)));
    }

    #[test]
    fn rejects_download_of_a_folder() {
        let context = context();
        let folder = root_path().join("folder");
        let result = resolve_download(&context, &folder.display().to_string());
        assert!(matches!(result, Err(ShareError::EntryNotFound { .. })));
    }

    #[test]
    fn accepts_download_of_a_file() {
        let context = context();
        let file = root_path().join("file.txt");
        let result = resolve_download(&context, &file.display().to_string());
        assert!(result.is_ok());
    }

    #[test]
    fn rejects_path_outside_shared_folder() {
        let context = context();
        let outside = if cfg!(windows) {
            r"C:\other\file.txt"
        } else {
            "/other/file.txt"
        };
        let result = browse(&context, outside);
        assert!(matches!(result, Err(ShareError::EntryNotFound { .. })));
    }
}
