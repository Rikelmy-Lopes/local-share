use std::sync::{Arc, RwLock};

use local_share_core::domain::AuthConfig;
use local_share_core::error::ShareError;
use local_share_core::ports::{AuthPort, SettingsRepository};

/// In-memory auth config backed by settings persistence.
pub struct AuthRepository {
    config: RwLock<AuthConfig>,
    settings: Arc<dyn SettingsRepository>,
}

impl AuthRepository {
    /// Create a new auth repository loading config from settings.
    pub fn new(settings: Arc<dyn SettingsRepository>) -> Result<Self, ShareError> {
        let settings_loaded = settings.load()?;
        let config = settings_loaded.auth().clone();
        Ok(Self {
            config: RwLock::new(config),
            settings,
        })
    }
}

impl AuthPort for AuthRepository {
    fn auth_config(&self) -> AuthConfig {
        self.config
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    fn set_auth_config(&self, config: AuthConfig) -> Result<(), ShareError> {
        // Update in-memory config
        *self
            .config
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = config.clone();

        // Persist to settings
        let current_settings = self.settings.load()?;
        let updated_settings = current_settings.with_auth(config);
        self.settings.save(updated_settings)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use local_share_core::domain::{AuthConfig, Settings};

    use super::*;

    #[derive(Default)]
    struct FakeSettings {
        saved: Mutex<Option<Settings>>,
        fail_load: bool,
        fail_save: bool,
    }

    impl SettingsRepository for FakeSettings {
        fn load(&self) -> Result<Settings, ShareError> {
            if self.fail_load {
                return Err(ShareError::Io {
                    detail: "load failed".to_owned(),
                });
            }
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
    fn loads_auth_from_settings() {
        let settings: Arc<dyn SettingsRepository> = Arc::new(FakeSettings::default());
        let repo = AuthRepository::new(settings).expect("repo created");
        assert!(!repo.auth_config().has_password());
    }

    #[test]
    fn updates_auth_and_persists() {
        let settings = Arc::new(FakeSettings::default());
        let repo = AuthRepository::new(Arc::clone(&settings) as Arc<dyn SettingsRepository>)
            .expect("repo created");

        let new_auth = AuthConfig::with_password("test123").expect("valid password");
        repo.set_auth_config(new_auth).expect("set auth");

        let guard = settings.saved.lock().expect("lock");
        let saved = guard.as_ref().expect("saved");
        assert!(saved.auth().has_password());
        assert!(saved.auth().verify_password("test123").expect("verify"));
    }

    #[test]
    fn in_memory_config_updated() {
        let settings: Arc<dyn SettingsRepository> = Arc::new(FakeSettings::default());
        let repo = AuthRepository::new(settings).expect("repo created");

        let new_auth = AuthConfig::with_password("test123").expect("valid password");
        repo.set_auth_config(new_auth).expect("set auth");

        assert!(repo.auth_config().has_password());
        assert!(repo
            .auth_config()
            .verify_password("test123")
            .expect("verify"));
    }
}
