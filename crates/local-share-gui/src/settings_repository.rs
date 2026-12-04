use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use local_share_core::domain::Settings;
use local_share_core::ports::SettingsRepository;
use local_share_core::ShareError;

/// Stores settings as JSON in the OS local app data directory.
pub struct JsonSettingsRepository {
    path: PathBuf,
}

impl JsonSettingsRepository {
    /// Create a repository that reads and writes `path`.
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    fn temporary_path(&self) -> PathBuf {
        let mut path = self.path.clone();
        let extension = path
            .extension()
            .map(|extension| format!("{}.tmp", extension.to_string_lossy()))
            .unwrap_or_else(|| "tmp".to_owned());
        path.set_extension(extension);
        path
    }
}

impl SettingsRepository for JsonSettingsRepository {
    fn load(&self) -> Result<Settings, ShareError> {
        let text = match fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(error) => {
                tracing::warn!(
                    error = %error,
                    path = %self.path.display(),
                    "settings file unavailable; using defaults"
                );
                return Ok(Settings::default());
            }
        };

        match Settings::from_json(&text) {
            Ok(settings) => {
                tracing::info!(port = settings.port(), "settings loaded");
                Ok(settings)
            }
            Err(error) => {
                tracing::warn!(
                    error = %error,
                    path = %self.path.display(),
                    "invalid settings; using defaults"
                );
                Ok(Settings::default())
            }
        }
    }

    fn save(&self, settings: Settings) -> Result<(), ShareError> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(|error| ShareError::Io {
                detail: format!("could not create {}: {error}", parent.display()),
            })?;
        }

        let temporary = self.temporary_path();
        write_atomically(&temporary, &self.path, &settings.to_json()).map_err(|error| {
            ShareError::Io {
                detail: format!("could not save {}: {error}", self.path.display()),
            }
        })
    }
}

fn write_atomically(temporary: &Path, destination: &Path, text: &str) -> std::io::Result<()> {
    let result = (|| {
        let mut file = fs::File::create(temporary)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        drop(file);
        fs::rename(temporary, destination)
    })();

    if result.is_err() {
        let _ = fs::remove_file(temporary);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn temporary_path_keeps_extension() {
        let repository = JsonSettingsRepository::new(PathBuf::from("settings.json"));
        assert_eq!(
            repository.temporary_path(),
            PathBuf::from("settings.json.tmp")
        );
    }
}
