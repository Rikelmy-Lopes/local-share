use local_share_core::i18n::{Locale, Translator};
use local_share_core::ShareError;

const ENGLISH: &str = include_str!("../../../locales/en.json");

/// Build the translator from translation files embedded at compile time.
pub fn build(locale: Locale) -> Result<Translator, ShareError> {
    Translator::from_json(locale, &[(Locale::En, ENGLISH)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_english_translator() {
        let translator = build(Locale::En).expect("translations load");
        assert_eq!(translator.locale(), Locale::En);
    }
}
