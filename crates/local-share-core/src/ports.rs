use std::net::IpAddr;
use std::path::Path;

use crate::domain::{AuthConfig, ServerConfig, Settings, SharedEntry};
use crate::error::ShareError;
use crate::i18n::Locale;

/// Starts and stops the HTTP server.
pub trait ServerPort: Send + Sync {
    /// Start the server on `address` and `config`.
    fn start(&self, config: ServerConfig, address: IpAddr) -> Result<(), ShareError>;

    /// Stop the server and wait for its thread to finish.
    fn stop(&self) -> Result<(), ShareError>;
}

/// Finds the device local network address.
pub trait NetworkInfoPort: Send + Sync {
    /// Local IPv4 or IPv6 address of the device.
    fn local_ip(&self) -> Result<IpAddr, ShareError>;
}

/// Stores and reads shared entries.
pub trait SharedEntryRepository: Send + Sync {
    /// Add a file or folder by path.
    ///
    /// Adding an already shared path is a no-op. A missing path returns
    /// [`ShareError::EntryNotFound`].
    fn add(&self, path: &Path) -> Result<(), ShareError>;

    /// Remove the entry stored at `path`.
    fn remove(&self, path: &Path) -> Result<(), ShareError>;

    /// Remove every entry.
    fn clear(&self) -> Result<(), ShareError>;

    /// Snapshot of the current entries.
    fn list(&self) -> Vec<SharedEntry>;
}

/// Loads and saves persistent settings.
pub trait SettingsRepository: Send + Sync {
    /// Load settings, falling back to defaults when the file is missing or invalid.
    fn load(&self) -> Result<Settings, ShareError>;

    /// Persist settings.
    fn save(&self, settings: Settings) -> Result<(), ShareError>;
}

/// Reports the system language.
pub trait LocalePort: Send + Sync {
    /// System locale, if supported or detectable.
    fn system_locale(&self) -> Option<Locale>;
}

/// Authentication and session management.
pub trait AuthPort: Send + Sync {
    /// Get the current auth configuration.
    fn auth_config(&self) -> AuthConfig;

    /// Update the auth configuration (password change/removal).
    fn set_auth_config(&self, config: AuthConfig) -> Result<(), ShareError>;
}
