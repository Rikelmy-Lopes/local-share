use std::sync::Arc;

use crate::command::CommandHandler;
use crate::commands::ChangePort;
use crate::domain::{validate_port, Settings};
use crate::error::ShareError;
use crate::ports::SettingsRepository;
use crate::state::AppState;

use super::record_error;

/// Handles [`ChangePort`].
pub struct ChangePortHandler {
    state: Arc<AppState>,
    settings: Arc<dyn SettingsRepository>,
}

impl ChangePortHandler {
    /// Create the handler.
    pub fn new(state: Arc<AppState>, settings: Arc<dyn SettingsRepository>) -> Self {
        Self { state, settings }
    }
}

impl CommandHandler<ChangePort> for ChangePortHandler {
    fn handle(&self, command: ChangePort) -> Result<(), ShareError> {
        self.state.set_last_error(None);

        let port = match validate_port(&command.port) {
            Ok(port) => port,
            Err(error) => {
                record_error(&self.state, &error);
                return Err(error);
            }
        };

        if self.state.status().is_active() {
            let error = ShareError::ServerRunning;
            record_error(&self.state, &error);
            return Err(error);
        }

        let settings = match Settings::new(port) {
            Ok(settings) => settings,
            Err(error) => {
                record_error(&self.state, &error);
                return Err(error);
            }
        };

        if let Err(error) = self.settings.save(settings) {
            record_error(&self.state, &error);
            return Err(error);
        }

        self.state.set_port(port);
        tracing::info!(port, "port changed");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use crate::domain::ServerStatus;

    use super::*;

    #[derive(Default)]
    struct FakeSettings {
        saved: Mutex<Option<Settings>>,
        fail_save: bool,
    }

    impl SettingsRepository for FakeSettings {
        fn load(&self) -> Result<Settings, ShareError> {
            Ok(Settings::default())
        }

        fn save(&self, settings: Settings) -> Result<(), ShareError> {
            if self.fail_save {
                return Err(ShareError::Io {
                    detail: "save failed".to_owned(),
                });
            }
            *self.saved.lock().expect("lock") = Some(settings);
            Ok(())
        }
    }

    #[test]
    fn saves_valid_port() {
        let state = Arc::new(AppState::new(1024));
        let settings = Arc::new(FakeSettings::default());

        ChangePortHandler::new(
            Arc::clone(&state),
            Arc::clone(&settings) as Arc<dyn SettingsRepository>,
        )
        .handle(ChangePort {
            port: "8080".to_owned(),
        })
        .expect("port changes");

        assert_eq!(state.port(), 8080);
        assert_eq!(
            settings
                .saved
                .lock()
                .expect("lock")
                .as_ref()
                .map(|item| item.port()),
            Some(8080)
        );
    }

    #[test]
    fn rejects_invalid_port() {
        let state = Arc::new(AppState::new(1024));
        let settings = Arc::new(FakeSettings::default());

        let result = ChangePortHandler::new(
            Arc::clone(&state),
            Arc::clone(&settings) as Arc<dyn SettingsRepository>,
        )
        .handle(ChangePort {
            port: "80".to_owned(),
        });

        assert!(matches!(result, Err(ShareError::InvalidPort { .. })));
        assert_eq!(state.port(), 1024);
        assert!(settings.saved.lock().expect("lock").is_none());
    }

    #[test]
    fn rejects_change_while_running() {
        let state = Arc::new(AppState::new(1024));
        state.set_status(ServerStatus::Running {
            address: "192.168.0.10:1024".to_owned(),
        });
        let settings = Arc::new(FakeSettings::default());

        let result = ChangePortHandler::new(Arc::clone(&state), settings).handle(ChangePort {
            port: "8080".to_owned(),
        });

        assert_eq!(result, Err(ShareError::ServerRunning));
    }

    #[test]
    fn validates_before_checking_server_status() {
        let state = Arc::new(AppState::new(1024));
        state.set_status(ServerStatus::Running {
            address: "192.168.0.10:1024".to_owned(),
        });

        let result = ChangePortHandler::new(Arc::clone(&state), Arc::new(FakeSettings::default()))
            .handle(ChangePort {
                port: "invalid".to_owned(),
            });

        assert!(matches!(result, Err(ShareError::InvalidPort { .. })));
    }

    #[test]
    fn does_not_store_port_when_save_fails() {
        let state = Arc::new(AppState::new(1024));
        let settings = Arc::new(FakeSettings {
            fail_save: true,
            ..Default::default()
        });

        let result = ChangePortHandler::new(Arc::clone(&state), settings).handle(ChangePort {
            port: "8080".to_owned(),
        });

        assert!(matches!(result, Err(ShareError::Io { .. })));
        assert_eq!(state.port(), 1024);
    }
}
