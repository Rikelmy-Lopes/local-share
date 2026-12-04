use std::collections::HashMap;

use serde_json::Value;

use crate::error::ShareError;

use super::{Locale, TextKey};

/// Looks up user-visible texts by key.
///
/// Translation files are embedded by the composition root and added with
/// [`Translator::add_locale`]. The translator has no file access.
#[derive(Debug, Clone)]
pub struct Translator {
    locales: HashMap<Locale, HashMap<String, String>>,
    current: Locale,
    fallback: Locale,
}

impl Translator {
    /// Create a translator for `current` with English as fallback.
    pub fn new(current: Locale) -> Self {
        Self {
            locales: HashMap::new(),
            current,
            fallback: Locale::FALLBACK,
        }
    }

    /// Create a translator from embedded translation JSON strings.
    pub fn from_json(current: Locale, translations: &[(Locale, &str)]) -> Result<Self, ShareError> {
        let mut translator = Self::new(current);
        for (locale, json) in translations {
            translator.add_locale(*locale, json)?;
        }
        Ok(translator)
    }

    /// Add or replace the translations of one locale.
    pub fn add_locale(&mut self, locale: Locale, json: &str) -> Result<(), ShareError> {
        let parsed: Value =
            serde_json::from_str(json).map_err(|error| ShareError::Translation {
                detail: format!("invalid JSON for locale {}: {error}", locale.code()),
            })?;
        let object = parsed.as_object().ok_or_else(|| ShareError::Translation {
            detail: format!("locale {} is not a JSON object", locale.code()),
        })?;

        let mut translations = HashMap::with_capacity(object.len());
        for (key, value) in object {
            let text = value.as_str().ok_or_else(|| ShareError::Translation {
                detail: format!(
                    "value of key {key} in locale {} is not a string",
                    locale.code()
                ),
            })?;
            translations.insert(key.clone(), text.to_owned());
        }
        self.locales.insert(locale, translations);
        Ok(())
    }

    /// Current locale.
    pub fn locale(&self) -> Locale {
        self.current
    }

    /// Translate a key, replacing `{name}` placeholders.
    ///
    /// Order: current locale, fallback locale, the key itself.
    pub fn translate(&self, key: TextKey) -> String {
        self.translate_args(key, &[])
    }

    /// Translate a key and replace `{name}` placeholders with `args`.
    pub fn translate_args(&self, key: TextKey, args: &[(&str, &str)]) -> String {
        let key_text = key.as_str();
        let template = self
            .lookup(self.current, key_text)
            .or_else(|| self.lookup(self.fallback, key_text));

        let Some(template) = template else {
            tracing::warn!(key = key_text, "translation key missing");
            return key_text.to_owned();
        };

        let mut text = template.to_owned();
        for (name, value) in args {
            text = text.replace(&format!("{{{name}}}"), value);
        }
        text
    }

    /// Format a byte count for the current locale.
    pub fn format_size(&self, bytes: u64) -> String {
        format_size(self.current, bytes)
    }

    fn lookup(&self, locale: Locale, key: &str) -> Option<&str> {
        self.locales
            .get(&locale)
            .and_then(|translations| translations.get(key))
            .map(String::as_str)
    }
}

/// Format a byte count with binary units for `locale`.
pub fn format_size(locale: Locale, bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let separator = match locale {
        Locale::En => '.',
    };

    if bytes < 1024 {
        return format!("{bytes} {}", UNITS[0]);
    }

    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit]).replace('.', &separator.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const EN: &str = include_str!("../../../../locales/en.json");

    fn english() -> Translator {
        Translator::from_json(Locale::En, &[(Locale::En, EN)]).expect("valid en.json")
    }

    #[test]
    fn translates_a_key() {
        let translator = english();
        assert_eq!(translator.translate(TextKey::ServerStart), "Start");
    }

    #[test]
    fn replaces_placeholders() {
        let translator = english();
        let text =
            translator.translate_args(TextKey::ServerAddress, &[("address", "192.168.0.10:1024")]);
        assert_eq!(text, "Open 192.168.0.10:1024 on another device");
    }

    #[test]
    fn falls_back_to_english() {
        let mut translator = Translator::new(Locale::En);
        translator
            .add_locale(Locale::En, EN)
            .expect("valid en.json");
        assert_eq!(translator.translate(TextKey::ServerStop), "Stop");
    }

    #[test]
    fn missing_key_returns_key_text() {
        let translator = Translator::new(Locale::En);
        assert_eq!(translator.translate(TextKey::ServerStart), "server.start");
    }

    #[test]
    fn every_key_exists_in_english_file() {
        let translator = english();
        for key in TextKey::ALL {
            let translated = translator.translate(*key);
            assert_ne!(
                translated,
                key.as_str(),
                "missing translation for {}",
                key.as_str()
            );
        }
    }

    #[test]
    fn rejects_invalid_json() {
        let result = Translator::from_json(Locale::En, &[(Locale::En, "{")]);
        assert!(matches!(result, Err(ShareError::Translation { .. })));
    }

    #[test]
    fn formats_sizes() {
        assert_eq!(format_size(Locale::En, 512), "512 B");
        assert_eq!(format_size(Locale::En, 1536), "1.5 KB");
        assert_eq!(format_size(Locale::En, 1024 * 1024), "1.0 MB");
    }
}
