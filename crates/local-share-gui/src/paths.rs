use std::path::PathBuf;

fn base_directory() -> Result<PathBuf, std::io::Error> {
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .ok_or_else(|| {
                std::io::Error::new(std::io::ErrorKind::NotFound, "LOCALAPPDATA is not set")
            })
    }

    #[cfg(not(target_os = "windows"))]
    {
        if let Some(state_home) = std::env::var_os("XDG_STATE_HOME") {
            return Ok(PathBuf::from(state_home));
        }
        std::env::var_os("HOME")
            .map(|home| PathBuf::from(home).join(".local").join("state"))
            .ok_or_else(|| {
                std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    "HOME and XDG_STATE_HOME are not set",
                )
            })
    }
}

/// Directory that holds application state, settings and logs.
pub fn application_directory() -> Result<PathBuf, std::io::Error> {
    Ok(base_directory()?.join("local-share"))
}

/// Path of the persisted settings file.
pub fn settings_file() -> Result<PathBuf, std::io::Error> {
    Ok(application_directory()?.join("settings.json"))
}

/// Path of the log file.
pub fn log_file() -> Result<PathBuf, std::io::Error> {
    Ok(application_directory()?
        .join("logs")
        .join("local-share.log"))
}
