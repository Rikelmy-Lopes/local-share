use std::sync::Arc;

use crate::command::CommandHandler;
use crate::commands::ChangePassword;
use crate::error::ShareError;
use crate::ports::{AuthPort, SettingsRepository};
use crate::state::AppState;

use super::record_error;

/// Handles [`ChangePassword`].
pub struct ChangePasswordHandler {
    state: Arc<AppState>,
    settings: Arc<dyn SettingsRepository>,
    auth: Arc<dyn AuthPort>,
}

impl ChangePasswordHandler {
    /// Create the handler.
    pub fn new(
        state: Arc<AppState>,
        settings: Arc<dyn SettingsRepository>,
        auth: Arc<dyn AuthPort>,
    ) -> Self {
        Self {
            state,
            settings,
            auth,
        }
    }
}

impl CommandHandler<ChangePassword> for ChangePasswordHandler {
    fn handle(&self, command: ChangePassword) -> Result<(), ShareError> {
        self.state.set_last_error(None);

        let current_auth = self.auth.auth_config();

        // Create new auth config. No current password is required.
        let new_auth = if command.new.is_empty() {
            current_auth.remove_password()
        } else {
            current_auth
                .change_password(&command.new)
                .inspect_err(|e| record_error(&self.state, e))?
        };

        // Load current settings and update auth
        let settings = self
            .settings
            .load()
            .inspect_err(|e| record_error(&self.state, e))?;
        let updated_settings = settings.with_auth(new_auth);

        // Save settings
        if let Err(error) = self.settings.save(updated_settings.clone()) {
            record_error(&self.state, &error);
            return Err(error);
        }

        // Update auth port (this invalidates all sessions via secret rotation)
        self.auth.set_auth_config(updated_settings.auth().clone())?;

        // Update auth enabled flag in state
        self.state
            .set_auth_enabled(updated_settings.auth().has_password());

        tracing::info!("password changed");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use crate::domain::{AuthConfig, Settings};
    use crate::ports::SettingsRepository;

    use super::*;

    #[derive(Default)]
    struct FakeAuth {
        config: Mutex<AuthConfig>,
        fail_set: bool,
    }

    impl AuthPort for FakeAuth {
        fn auth_config(&self) -> AuthConfig {
            self.config.lock().expect("lock").clone()
        }

        fn set_auth_config(&self, config: AuthConfig) -> Result<(), ShareError> {
            if self.fail_set {
                return Err(ShareError::Internal {
                    detail: "set auth failed".to_owned(),
                });
            }
            *self.config.lock().expect("lock") = config;
            Ok(())
        }
    }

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

    fn handler(
        state: Arc<AppState>,
        settings: Arc<FakeSettings>,
        auth: Arc<FakeAuth>,
    ) -> ChangePasswordHandler {
        ChangePasswordHandler::new(state, settings, auth)
    }

    #[test]
    fn sets_password_when_none_exists() {
        let state = Arc::new(AppState::new(1024));
        let settings = Arc::new(FakeSettings::default());
        let auth = Arc::new(FakeAuth::default());

        handler(Arc::clone(&state), Arc::clone(&settings), Arc::clone(&auth))
            .handle(ChangePassword {
                new: "newpass".to_owned(),
            })
            .expect("password set");

        let guard = settings.saved.lock().expect("lock");
        let saved = guard.as_ref().expect("saved");
        assert!(saved.auth().has_password());
        assert!(saved.auth().verify_password("newpass").expect("verify"));
        let auth_config = auth.auth_config();
        assert!(auth_config.has_password());
        assert!(auth_config.verify_password("newpass").expect("verify"));
    }

    #[test]
    fn changes_existing_password() {
        let state = Arc::new(AppState::new(1024));
        let settings = Arc::new(FakeSettings::default());
        let auth = Arc::new(FakeAuth {
            config: Mutex::new(AuthConfig::with_password("old").expect("valid")),
            ..Default::default()
        });

        handler(Arc::clone(&state), Arc::clone(&settings), Arc::clone(&auth))
            .handle(ChangePassword {
                new: "new".to_owned(),
            })
            .expect("password changed");

        let guard = settings.saved.lock().expect("lock");
        let saved = guard.as_ref().expect("saved");
        assert!(saved.auth().verify_password("new").expect("verify"));
        assert!(!saved.auth().verify_password("old").expect("verify"));
        let auth_config = auth.auth_config();
        assert!(auth_config.verify_password("new").expect("verify"));
    }

    #[test]
    fn removes_password() {
        let state = Arc::new(AppState::new(1024));
        let settings = Arc::new(FakeSettings::default());
        let auth = Arc::new(FakeAuth {
            config: Mutex::new(AuthConfig::with_password("old").expect("valid")),
            ..Default::default()
        });

        handler(Arc::clone(&state), Arc::clone(&settings), Arc::clone(&auth))
            .handle(ChangePassword { new: String::new() })
            .expect("password removed");

        let guard = settings.saved.lock().expect("lock");
        let saved = guard.as_ref().expect("saved");
        assert!(!saved.auth().has_password());
        let auth_config = auth.auth_config();
        assert!(!auth_config.has_password());
    }

    #[test]
    fn rotates_session_secret_on_password_change() {
        let state = Arc::new(AppState::new(1024));
        let settings = Arc::new(FakeSettings::default());
        let auth = Arc::new(FakeAuth {
            config: Mutex::new(AuthConfig::with_password("old").expect("valid")),
            ..Default::default()
        });
        let old_secret = auth.auth_config().session_secret.clone();

        handler(Arc::clone(&state), Arc::clone(&settings), Arc::clone(&auth))
            .handle(ChangePassword {
                new: "new".to_owned(),
            })
            .expect("password changed");

        let new_secret = auth.auth_config().session_secret.clone();
        assert_ne!(old_secret, new_secret);
    }

    #[test]
    fn rotates_session_secret_on_password_removal() {
        let state = Arc::new(AppState::new(1024));
        let settings = Arc::new(FakeSettings::default());
        let auth = Arc::new(FakeAuth {
            config: Mutex::new(AuthConfig::with_password("old").expect("valid")),
            ..Default::default()
        });
        let old_secret = auth.auth_config().session_secret.clone();

        handler(Arc::clone(&state), Arc::clone(&settings), Arc::clone(&auth))
            .handle(ChangePassword { new: String::new() })
            .expect("password removed");

        let new_secret = auth.auth_config().session_secret.clone();
        assert_ne!(old_secret, new_secret);
    }
}
