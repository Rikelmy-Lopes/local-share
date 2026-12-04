use crate::i18n::TextKey;

/// Errors returned by commands, ports and adapters.
///
/// Domain errors carry a [`TextKey`]. The UI and the website translate the key
/// when they draw the message.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ShareError {
    #[error("entry not found: {path}")]
    EntryNotFound { path: String },

    #[error("access denied: {path}")]
    AccessDenied { path: String },

    #[error("port {port} is already in use")]
    PortInUse { port: u16 },

    #[error("invalid port: {value}")]
    InvalidPort { value: String },

    #[error("server is running")]
    ServerRunning,

    #[error("no local network found")]
    NoNetwork,

    #[error("invalid path: {detail}")]
    InvalidPath { detail: String },

    #[error("I/O error: {detail}")]
    Io { detail: String },

    #[error("settings error: {detail}")]
    Settings { detail: String },

    #[error("translation error: {detail}")]
    Translation { detail: String },

    #[error("command handler already registered: {command}")]
    CommandAlreadyRegistered { command: &'static str },

    #[error("command has no handler: {command}")]
    UnhandledCommand { command: &'static str },

    #[error("internal error: {detail}")]
    Internal { detail: String },
}

impl ShareError {
    /// Translation key shown to the user for this error.
    pub fn text_key(&self) -> TextKey {
        match self {
            Self::EntryNotFound { .. } => TextKey::ErrorEntryNotFound,
            Self::AccessDenied { .. } => TextKey::ErrorAccessDenied,
            Self::PortInUse { .. } => TextKey::ErrorPortInUse,
            Self::InvalidPort { .. } => TextKey::ErrorInvalidPort,
            Self::ServerRunning => TextKey::ErrorServerRunningChangePort,
            Self::NoNetwork => TextKey::ErrorNoNetwork,
            Self::InvalidPath { .. } => TextKey::ErrorInvalidPath,
            Self::Io { .. } => TextKey::ErrorIo,
            Self::Settings { .. } => TextKey::ErrorSettings,
            Self::Translation { .. } => TextKey::ErrorTranslation,
            Self::CommandAlreadyRegistered { .. } => TextKey::ErrorCommandAlreadyRegistered,
            Self::UnhandledCommand { .. } => TextKey::ErrorUnhandledCommand,
            Self::Internal { .. } => TextKey::ErrorInternal,
        }
    }

    /// Internal errors are logged, never shown to the user.
    pub fn is_internal(&self) -> bool {
        matches!(
            self,
            Self::CommandAlreadyRegistered { .. }
                | Self::UnhandledCommand { .. }
                | Self::Internal { .. }
        )
    }
}

impl From<std::io::Error> for ShareError {
    fn from(error: std::io::Error) -> Self {
        Self::Io {
            detail: error.to_string(),
        }
    }
}
