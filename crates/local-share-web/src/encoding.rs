use std::path::Path;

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

    use super::*;

    fn folder_path() -> PathBuf {
        if cfg!(windows) {
            PathBuf::from(r"C:\share")
        } else {
            PathBuf::from("/share")
        }
    }

    #[test]
    fn encodes_spaces_and_separators() {
        let path = folder_path().join("a b.txt");
        let encoded = encode_path(&path);
        assert!(!encoded.contains(' '));
        assert!(!encoded.contains('\\'));
    }

    #[test]
    fn keeps_colons_and_unicode_bytes_encoded() {
        let path = folder_path().join("ação.txt");
        let encoded = encode_path(&path);
        assert!(encoded.contains(':') || !cfg!(windows));
        assert!(encoded.contains("%C3%A7"));
    }
}
