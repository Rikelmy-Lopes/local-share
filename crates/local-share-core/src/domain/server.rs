use crate::error::ShareError;
use crate::i18n::TextKey;

/// HTTP server configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServerConfig {
    /// Port the server listens on.
    pub port: u16,
}

impl ServerConfig {
    /// Create a config for `port`.
    pub fn new(port: u16) -> Self {
        Self { port }
    }
}

/// Current state of the HTTP server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServerStatus {
    /// The server is not running.
    Stopped,
    /// The server is starting.
    Starting,
    /// The server is running and reachable at `address`.
    Running {
        /// Address to open on another device, for example `192.168.0.10:1024`.
        address: String,
    },
    /// The server failed and holds the failure reason.
    Error(ShareError),
}

impl ServerStatus {
    /// Whether the server is running or starting.
    pub fn is_active(&self) -> bool {
        matches!(self, Self::Starting | Self::Running { .. })
    }

    /// Translation key for the status label.
    pub fn text_key(&self) -> TextKey {
        match self {
            Self::Stopped => TextKey::ServerStatusStopped,
            Self::Starting => TextKey::ServerStatusStarting,
            Self::Running { .. } => TextKey::ServerStatusRunning,
            Self::Error(_) => TextKey::ServerStatusError,
        }
    }

    /// Address shown to the user while the server runs.
    pub fn address(&self) -> Option<&str> {
        match self {
            Self::Running { address } => Some(address),
            _ => None,
        }
    }
}
