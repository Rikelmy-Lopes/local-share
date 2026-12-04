use std::fmt;

/// Language code supported by the program.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Locale {
    /// English.
    En,
}

impl Locale {
    /// Supported locales.
    pub const SUPPORTED: &'static [Locale] = &[Locale::En];

    /// Fallback locale used when a translation is missing.
    pub const FALLBACK: Locale = Locale::En;

    /// Short language code used in translation file names.
    pub fn code(self) -> &'static str {
        match self {
            Self::En => "en",
        }
    }

    /// Parse a system locale code such as `en` or `en-US`.
    pub fn from_code(code: &str) -> Option<Self> {
        let language = code.split(['-', '_']).next().unwrap_or(code);
        Self::SUPPORTED
            .iter()
            .copied()
            .find(|locale| locale.code().eq_ignore_ascii_case(language))
    }
}

impl fmt::Display for Locale {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.code())
    }
}
