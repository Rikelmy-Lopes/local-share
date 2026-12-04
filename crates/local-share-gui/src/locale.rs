use local_share_core::i18n::Locale;
use local_share_core::ports::LocalePort;

/// Reads the language configured in the operating system.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemLocale;

impl LocalePort for SystemLocale {
    fn system_locale(&self) -> Option<Locale> {
        sys_locale::get_locale()
            .as_deref()
            .and_then(Locale::from_code)
    }
}
