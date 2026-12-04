use std::fs::File;
use std::path::{Path, PathBuf};

use axum::http::StatusCode;
use local_share_core::domain::{
    path_equals, path_starts_with, strip_path_prefix, SharedEntry, SharedEntryKind,
};
use local_share_core::error::ShareError;
use local_share_core::i18n::TextKey;
use serde_json::{json, Map, Value};

use crate::context::{validate, ValidatedPath, WebContext};
use crate::filesystem::{DirectoryItem, FileMetadata};

/// A complete HTTP response body ready to send.
pub(crate) struct Page {
    pub status: StatusCode,
    pub content_type: &'static str,
    pub body: String,
}

impl Page {
    fn json(body: String) -> Self {
        Self {
            status: StatusCode::OK,
            content_type: "application/json; charset=utf-8",
            body,
        }
    }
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

/// Build the JSON text catalogue used by the page scripts.
pub(crate) fn texts_json(context: &WebContext) -> Page {
    let mut texts = Map::with_capacity(TextKey::ALL.len());
    for key in TextKey::ALL {
        texts.insert(
            key.as_str().to_owned(),
            Value::String(context.translator.translate(*key)),
        );
    }
    Page::json(
        json!({
            "locale": context.translator.locale().code(),
            "texts": texts,
        })
        .to_string(),
    )
}

/// Build the JSON folder listing.
pub(crate) fn browse_json(context: &WebContext, raw_path: &str) -> Result<Page, ShareError> {
    let (validated, items) = load_folder(context, raw_path)?;
    let items = items.iter().map(item_json).collect::<Vec<_>>();
    let value = json!({
        "path": validated.path.to_string_lossy(),
        "entry": {
            "name": validated.entry.name(),
            "path": validated.entry.path().to_string_lossy(),
        },
        "parent": parent_path(&validated).map(|path| path.to_string_lossy().into_owned()),
        "breadcrumb": breadcrumb(&validated),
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

/// Validate and open a file for inline preview.
///
/// Only text, image and video types are previewable.
pub(crate) fn preview(context: &WebContext, raw_path: &str) -> Result<Preview, ShareError> {
    let (validated, metadata) = resolve_download(context, raw_path)?;
    let name = validated
        .path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "preview".to_owned());
    let content_type = preview_content_type(&name).ok_or_else(|| ShareError::InvalidPath {
        detail: format!("preview is not allowed: {}", validated.path.display()),
    })?;
    let file = context.filesystem.open(&validated.canonical_path)?;

    Ok(Preview {
        file,
        name,
        size: metadata.size,
        content_type,
    })
}

/// Content type used for a preview, or `None` when the type is not previewable.
pub(crate) fn preview_content_type(name: &str) -> Option<&'static str> {
    let extension = name.rsplit_once('.')?.1.to_ascii_lowercase();
    match extension.as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "gif" => Some("image/gif"),
        "webp" => Some("image/webp"),
        "bmp" => Some("image/bmp"),
        "avif" => Some("image/avif"),
        "heic" => Some("image/heic"),
        "tif" | "tiff" => Some("image/tiff"),
        "ico" => Some("image/x-icon"),
        "svg" => Some("image/svg+xml"),
        "mp4" | "m4v" => Some("video/mp4"),
        "webm" => Some("video/webm"),
        "ogv" => Some("video/ogg"),
        "mov" => Some("video/quicktime"),
        "avi" => Some("video/x-msvideo"),
        "mkv" => Some("video/x-matroska"),
        "flv" => Some("video/x-flv"),
        "wmv" => Some("video/x-ms-wmv"),
        "3gp" => Some("video/3gpp"),
        "mpeg" | "mpg" => Some("video/mpeg"),
        _ => text_preview_type(&extension),
    }
}

fn text_preview_type(extension: &str) -> Option<&'static str> {
    match extension {
        "txt" | "md" | "csv" | "log" | "json" | "xml" | "yaml" | "yml" | "toml" | "ini" | "cfg"
        | "conf" | "html" | "htm" | "css" | "js" | "ts" | "rs" | "py" | "c" | "h" | "cpp"
        | "java" | "sh" | "bat" => Some("text/plain; charset=utf-8"),
        _ => None,
    }
}

/// Build a JSON error response.
pub(crate) fn error_json(context: &WebContext, error: &ShareError) -> Page {
    let status = status_for(error);
    Page {
        status,
        content_type: "application/json; charset=utf-8",
        body: json!({
            "message": context.translator.translate(error.text_key()),
            "status": status.as_u16(),
        })
        .to_string(),
    }
}

/// HTTP status for a domain error.
pub(crate) fn status_for(error: &ShareError) -> StatusCode {
    match error {
        ShareError::EntryNotFound { .. } | ShareError::InvalidPath { .. } => StatusCode::NOT_FOUND,
        ShareError::AccessDenied { .. } => StatusCode::FORBIDDEN,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

/// A validated file ready to stream.
pub(crate) struct Download {
    pub file: File,
    pub name: String,
    pub size: u64,
}

/// A validated file ready to show inline.
pub(crate) struct Preview {
    pub file: File,
    pub name: String,
    pub size: u64,
    pub content_type: &'static str,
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

fn parent_path(validated: &ValidatedPath) -> Option<PathBuf> {
    if path_equals(&validated.path, validated.entry.path()) {
        return None;
    }
    Some(
        validated
            .path
            .parent()
            .unwrap_or_else(|| validated.entry.path())
            .to_path_buf(),
    )
}

fn breadcrumb(validated: &ValidatedPath) -> Vec<Value> {
    let mut crumbs = vec![json!({
        "name": validated.entry.name(),
        "path": validated.entry.path().to_string_lossy(),
    })];

    if let Some(relative) = strip_path_prefix(validated.entry.path(), &validated.path) {
        let mut current = validated.entry.path().to_path_buf();
        for component in relative.components() {
            current.push(component);
            crumbs.push(json!({
                "name": component.as_os_str().to_string_lossy(),
                "path": current.to_string_lossy(),
            }));
        }
    }

    crumbs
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
        canonical: HashMap<PathBuf, PathBuf>,
        directories: HashMap<PathBuf, Vec<DirectoryItem>>,
        files: HashMap<PathBuf, u64>,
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

        fn canonicalize(&self, path: &Path) -> Result<PathBuf, ShareError> {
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

    fn root_path() -> PathBuf {
        if cfg!(windows) {
            PathBuf::from(r"C:\share")
        } else {
            PathBuf::from("/share")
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

    fn body(page: &Page) -> Value {
        serde_json::from_str(&page.body).expect("valid JSON")
    }

    #[test]
    fn entries_json_has_entries() {
        let context = context();
        let page = entries_json(&context);
        let value = body(&page);
        assert_eq!(value.as_array().expect("array").len(), 2);
        assert_eq!(value[0]["kind"], "folder");
    }

    #[test]
    fn texts_json_includes_web_keys() {
        let context = context();
        let page = texts_json(&context);
        let value = body(&page);
        assert_eq!(value["locale"], "en");
        assert!(value["texts"]["web.download"].is_string());
        assert!(value["texts"]["error.access_denied"].is_string());
    }

    #[test]
    fn browse_json_lists_sorted_items() {
        let context = context();
        let page = browse_json(&context, &root_path().display().to_string()).expect("browse works");
        let value = body(&page);
        let items = value["items"].as_array().expect("items");
        assert_eq!(items[0]["name"], "folder");
        assert_eq!(items[1]["name"], "file.txt");
    }

    #[test]
    fn browse_json_includes_breadcrumb_and_parent() {
        let context = context();
        let folder = root_path().join("folder");
        let page = browse_json(&context, &folder.display().to_string()).expect("browse works");
        let value = body(&page);

        assert_eq!(value["entry"]["name"], "share");
        assert_eq!(value["breadcrumb"].as_array().expect("crumbs").len(), 2);
        assert_eq!(value["parent"], root_path().to_string_lossy().into_owned());

        let root = browse_json(&context, &root_path().display().to_string()).expect("browse works");
        assert!(body(&root)["parent"].is_null());
    }

    #[test]
    fn browse_uses_requested_paths_for_child_links() {
        let root = root_path();
        let requested_child = root.join("folder");
        let canonical_root = if cfg!(windows) {
            PathBuf::from(r"\\?\C:\share")
        } else {
            PathBuf::from("/canonical/share")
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

        let page = browse_json(&context, &root.display().to_string()).expect("browse works");
        let value = body(&page);
        let items = value["items"].as_array().expect("items");
        assert_eq!(
            items[0]["path"].as_str().expect("path"),
            requested_child.to_string_lossy()
        );
        assert_ne!(
            items[0]["path"].as_str().expect("path"),
            canonical_child.to_string_lossy()
        );
    }

    #[test]
    fn maps_previewable_content_types() {
        assert_eq!(preview_content_type("photo.PNG"), Some("image/png"));
        assert_eq!(preview_content_type("clip.mp4"), Some("video/mp4"));
        assert_eq!(
            preview_content_type("notes.txt"),
            Some("text/plain; charset=utf-8")
        );
        assert_eq!(preview_content_type("archive.zip"), None);
        assert_eq!(preview_content_type("README"), None);
    }

    #[test]
    fn rejects_preview_of_a_folder() {
        let context = context();
        let folder = root_path().join("folder");
        let result = preview(&context, &folder.display().to_string());
        assert!(matches!(result, Err(ShareError::EntryNotFound { .. })));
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
        let result = browse_json(&context, outside);
        assert!(matches!(result, Err(ShareError::EntryNotFound { .. })));
    }

    #[test]
    fn maps_access_denied_to_forbidden() {
        let error = ShareError::AccessDenied {
            path: "shared".to_owned(),
        };
        assert_eq!(status_for(&error), StatusCode::FORBIDDEN);
    }

    #[test]
    fn error_json_returns_translated_message() {
        let context = context();
        let error = ShareError::AccessDenied {
            path: "shared".to_owned(),
        };
        let page = error_json(&context, &error);
        assert_eq!(page.status, StatusCode::FORBIDDEN);
        let value = body(&page);
        assert!(value["message"]
            .as_str()
            .expect("message")
            .contains("do not have permission"));
    }
}
