use std::sync::{Arc, RwLock};

use crate::domain::{ServerStatus, SharedEntry};
use crate::error::ShareError;

/// Immutable view of the shared application state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppSnapshot {
    /// Shared entries shown by the UI and served by the website.
    pub entries: Vec<SharedEntry>,
    /// Current server status.
    pub status: ServerStatus,
    /// Configured server port.
    pub port: u16,
    /// Whether password authentication is enabled.
    pub auth_enabled: bool,
    /// Last user-facing error.
    pub last_error: Option<ShareError>,
}

#[derive(Debug)]
struct AppStateData {
    entries: Vec<SharedEntry>,
    status: ServerStatus,
    port: u16,
    auth_enabled: bool,
    last_error: Option<ShareError>,
}

/// Shared application state.
///
/// Handlers write to it. The UI reads snapshots. It never stores translated text.
#[derive(Debug, Clone)]
pub struct AppState {
    inner: Arc<RwLock<AppStateData>>,
}

impl AppState {
    /// Create state with `port` and no entries.
    pub fn new(port: u16) -> Self {
        Self {
            inner: Arc::new(RwLock::new(AppStateData {
                entries: Vec::new(),
                status: ServerStatus::Stopped,
                port,
                auth_enabled: false,
                last_error: None,
            })),
        }
    }

    /// Read a consistent snapshot.
    pub fn snapshot(&self) -> AppSnapshot {
        let state = self.read();
        AppSnapshot {
            entries: state.entries.clone(),
            status: state.status.clone(),
            port: state.port,
            auth_enabled: state.auth_enabled,
            last_error: state.last_error.clone(),
        }
    }

    /// Current server status.
    pub fn status(&self) -> ServerStatus {
        self.read().status.clone()
    }

    /// Configured port.
    pub fn port(&self) -> u16 {
        self.read().port
    }

    /// Shared entries snapshot.
    pub fn entries(&self) -> Vec<SharedEntry> {
        self.read().entries.clone()
    }

    pub(crate) fn set_entries(&self, entries: Vec<SharedEntry>) {
        self.write().entries = entries;
    }

    pub(crate) fn set_status(&self, status: ServerStatus) {
        self.write().status = status;
    }

    pub(crate) fn set_port(&self, port: u16) {
        self.write().port = port;
    }

    pub(crate) fn set_last_error(&self, error: Option<ShareError>) {
        self.write().last_error = error;
    }

    /// Set whether password authentication is enabled.
    pub fn set_auth_enabled(&self, enabled: bool) {
        self.write().auth_enabled = enabled;
    }

    fn read(&self) -> std::sync::RwLockReadGuard<'_, AppStateData> {
        self.inner
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn write(&self) -> std::sync::RwLockWriteGuard<'_, AppStateData> {
        self.inner
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_stopped_with_port() {
        let state = AppState::new(8080);
        let snapshot = state.snapshot();
        assert_eq!(snapshot.port, 8080);
        assert_eq!(snapshot.status, ServerStatus::Stopped);
        assert!(snapshot.entries.is_empty());
        assert!(snapshot.last_error.is_none());
    }
}
