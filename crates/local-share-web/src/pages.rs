use std::path::Path;

use local_share_core::domain::{path_equals, strip_path_prefix, SharedEntry, SharedEntryKind};
use local_share_core::error::ShareError;
use local_share_core::i18n::{TextKey, Translator};

use crate::context::ValidatedPath;
use crate::filesystem::DirectoryItem;

const STYLE: &str = r#"
:root { color-scheme: light dark; }
* { box-sizing: border-box; }
body {
    margin: 0;
    background: #f3f4f6;
    color: #111827;
    font-family: system-ui, -apple-system, "Segoe UI", sans-serif;
}
main { max-width: 860px; margin: 0 auto; padding: 24px 16px 48px; }
h1 { font-size: 1.5rem; margin: 0 0 20px; }
a { color: #1d4ed8; text-decoration: none; }
a:hover { text-decoration: underline; }
.breadcrumb { margin-bottom: 16px; font-size: 0.95rem; }
.breadcrumb span { margin: 0 6px; color: #6b7280; }
.entries { list-style: none; margin: 0; padding: 0; border: 1px solid #d1d5db; border-radius: 8px; overflow: hidden; }
.entry { display: flex; align-items: center; gap: 12px; padding: 12px 16px; background: #ffffff; }
.entry + .entry { border-top: 1px solid #e5e7eb; }
.entry .name { flex: 1; min-width: 0; overflow-wrap: anywhere; }
.entry .meta { color: #6b7280; font-size: 0.9rem; white-space: nowrap; }
.entry .action { font-size: 0.9rem; }
.empty { padding: 24px 16px; background: #ffffff; border: 1px solid #d1d5db; border-radius: 8px; color: #6b7280; }
.parent { display: inline-block; margin-bottom: 16px; }
@media (prefers-color-scheme: dark) {
    body { background: #111827; color: #f9fafb; }
    a { color: #93c5fd; }
    .entries, .empty { border-color: #374151; }
    .entry { background: #1f2937; }
    .entry + .entry { border-color: #374151; }
    .entry .meta, .empty, .breadcrumb span { color: #9ca3af; }
}
"#;

/// Render the root page listing every shared entry.
pub fn root(translator: &Translator, entries: &[SharedEntry]) -> String {
    let body = if entries.is_empty() {
        format!(
            "<p class=\"empty\">{}</p>",
            html_escape(&translator.translate(TextKey::WebEmpty))
        )
    } else {
        let items = entries
            .iter()
            .map(|entry| entry_row(translator, entry))
            .collect::<String>();
        format!("<ul class=\"entries\">{items}</ul>")
    };

    page(
        translator,
        &translator.translate(TextKey::WebHeading),
        &body,
    )
}

/// Render a folder listing.
pub fn browse(
    translator: &Translator,
    validated: &ValidatedPath,
    items: &[DirectoryItem],
) -> String {
    let breadcrumb = breadcrumb(translator, validated);
    let parent = if path_equals(&validated.path, validated.entry.path()) {
        String::new()
    } else {
        let parent_path = validated.path.parent().unwrap_or(validated.entry.path());
        format!(
            "<a class=\"parent\" href=\"/browse/{}\">&larr; {}</a>",
            encode_path(parent_path),
            html_escape(&translator.translate(TextKey::WebParentFolder))
        )
    };

    let listing = if items.is_empty() {
        format!(
            "<p class=\"empty\">{}</p>",
            html_escape(&translator.translate(TextKey::WebFolderEmpty))
        )
    } else {
        let rows = items
            .iter()
            .map(|item| item_row(translator, item))
            .collect::<String>();
        format!("<ul class=\"entries\">{rows}</ul>")
    };

    page(
        translator,
        validated.entry.name(),
        &format!("{breadcrumb}{parent}{listing}"),
    )
}

/// Render an error page.
pub fn error(translator: &Translator, error: &ShareError) -> String {
    let message = translator.translate(error.text_key());
    page(
        translator,
        &translator.translate(TextKey::WebNotFound),
        &format!("<p class=\"empty\">{}</p>", html_escape(&message)),
    )
}

fn entry_row(translator: &Translator, entry: &SharedEntry) -> String {
    let name = html_escape(entry.name());
    match entry.kind() {
        SharedEntryKind::Folder => format!(
            "<li class=\"entry\"><a class=\"name\" href=\"/browse/{}\">{name}</a></li>",
            encode_path(entry.path())
        ),
        SharedEntryKind::File => {
            let encoded = encode_path(entry.path());
            let size = entry
                .size()
                .map(|size| translator.format_size(size))
                .unwrap_or_default();
            format!(
                "<li class=\"entry\"><a class=\"name\" href=\"/files/{encoded}\">{name}</a><span class=\"meta\">{}</span><a class=\"action\" href=\"/files/{encoded}\">{}</a></li>",
                html_escape(&size),
                html_escape(&translator.translate(TextKey::WebDownload))
            )
        }
    }
}

fn item_row(translator: &Translator, item: &DirectoryItem) -> String {
    let name = html_escape(&item.name);
    if item.is_directory {
        format!(
            "<li class=\"entry\"><a class=\"name\" href=\"/browse/{}\">{name}</a></li>",
            encode_path(&item.path)
        )
    } else {
        let encoded = encode_path(&item.path);
        let size = item
            .size
            .map(|size| translator.format_size(size))
            .unwrap_or_default();
        format!(
            "<li class=\"entry\"><a class=\"name\" href=\"/files/{encoded}\">{name}</a><span class=\"meta\">{}</span><a class=\"action\" href=\"/files/{encoded}\">{}</a></li>",
            html_escape(&size),
            html_escape(&translator.translate(TextKey::WebDownload))
        )
    }
}

fn breadcrumb(translator: &Translator, validated: &ValidatedPath) -> String {
    let mut links = format!(
        "<a href=\"/browse/{}\">{}</a>",
        encode_path(validated.entry.path()),
        html_escape(validated.entry.name())
    );

    if let Some(relative) = strip_path_prefix(validated.entry.path(), &validated.path) {
        let mut current = validated.entry.path().to_path_buf();
        for component in relative.components() {
            current.push(component);
            links.push_str("<span>/</span>");
            links.push_str(&format!(
                "<a href=\"/browse/{}\">{}</a>",
                encode_path(&current),
                html_escape(&component.as_os_str().to_string_lossy())
            ));
        }
    }

    format!(
        "<nav class=\"breadcrumb\" aria-label=\"{}\">{links}</nav>",
        html_escape(&translator.translate(TextKey::WebHeading))
    )
}

fn page(translator: &Translator, heading: &str, body: &str) -> String {
    let title = translator.translate(TextKey::AppTitle);
    format!(
        "<!doctype html>\n<html lang=\"{lang}\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{title}</title>\n<style>{STYLE}</style>\n</head>\n<body>\n<main>\n<h1>{heading}</h1>\n{body}\n</main>\n</body>\n</html>\n",
        lang = translator.locale().code(),
        title = html_escape(&title),
        heading = html_escape(heading),
    )
}

pub(crate) fn html_escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            _ => escaped.push(character),
        }
    }
    escaped
}

/// Percent-encode a path for a URL path segment.
pub(crate) fn encode_path(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    let mut encoded = String::with_capacity(text.len());
    for byte in text.bytes() {
        let allowed =
            byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~' | b':');
        if allowed {
            encoded.push(char::from(byte));
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use local_share_core::i18n::Locale;

    use super::*;

    const EN: &str = include_str!("../../../locales/en.json");

    fn translator() -> Translator {
        Translator::from_json(Locale::En, &[(Locale::En, EN)]).expect("valid en.json")
    }

    fn folder_path() -> PathBuf {
        if cfg!(windows) {
            PathBuf::from(r"C:\share")
        } else {
            PathBuf::from("/share")
        }
    }

    fn file_path() -> PathBuf {
        if cfg!(windows) {
            PathBuf::from(r"C:\share\file.txt")
        } else {
            PathBuf::from("/share/file.txt")
        }
    }

    fn validated_folder() -> ValidatedPath {
        ValidatedPath {
            entry: SharedEntry::folder(folder_path()).expect("valid entry"),
            path: folder_path(),
            canonical_path: folder_path(),
        }
    }

    #[test]
    fn root_shows_empty_message() {
        let html = root(&translator(), &[]);
        assert!(html.contains("No files or folders available"));
    }

    #[test]
    fn root_lists_files_and_folders() {
        let entries = vec![
            SharedEntry::folder(folder_path()).expect("valid folder"),
            SharedEntry::file(file_path(), 1536).expect("valid file"),
        ];
        let html = root(&translator(), &entries);
        assert!(html.contains("/browse/"));
        assert!(html.contains("/files/"));
        assert!(html.contains("1.5 KB"));
        assert!(html.contains("Download"));
    }

    #[test]
    fn browse_shows_empty_folder_message() {
        let html = browse(&translator(), &validated_folder(), &[]);
        assert!(html.contains("This folder is empty"));
    }

    #[test]
    fn browse_escapes_names() {
        let items = vec![DirectoryItem {
            name: "<script>.txt".to_owned(),
            path: folder_path().join("<script>.txt"),
            is_directory: false,
            size: Some(1),
        }];
        let html = browse(&translator(), &validated_folder(), &items);
        assert!(html.contains("&lt;script&gt;.txt"));
        assert!(!html.contains("<script>"));
    }

    #[test]
    fn encodes_spaces_and_separators() {
        let path = folder_path().join("a b.txt");
        let encoded = encode_path(&path);
        assert!(!encoded.contains(' '));
        assert!(!encoded.contains('\\'));
    }

    #[test]
    fn error_page_uses_error_text() {
        let failure = ShareError::EntryNotFound {
            path: "x".to_owned(),
        };
        let html = error(&translator(), &failure);
        assert!(html.contains("File or folder not found"));
    }
}
