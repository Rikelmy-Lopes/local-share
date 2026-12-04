use serde_json::Value;

use crate::error::ShareError;

/// Default server port.
pub const DEFAULT_PORT: u16 = 1024;
/// Lowest allowed server port.
pub const MIN_PORT: u16 = 1024;
/// Highest allowed server port.
pub const MAX_PORT: u16 = 65535;

/// Persisted user settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    port: u16,
}

impl Settings {
    /// Create settings with a validated port.
    pub fn new(port: u16) -> Result<Self, ShareError> {
        if !(MIN_PORT..=MAX_PORT).contains(&port) {
            return Err(ShareError::InvalidPort {
                value: port.to_string(),
            });
        }
        Ok(Self { port })
    }

    /// Server port.
    pub fn port(&self) -> u16 {
        self.port
    }

    /// Parse settings from a JSON string.
    pub fn from_json(json: &str) -> Result<Self, ShareError> {
        let value: Value = serde_json::from_str(json).map_err(|error| ShareError::Settings {
            detail: format!("invalid settings JSON: {error}"),
        })?;
        let object = value.as_object().ok_or_else(|| ShareError::Settings {
            detail: "settings JSON is not an object".to_owned(),
        })?;
        let port =
            object
                .get("port")
                .and_then(Value::as_u64)
                .ok_or_else(|| ShareError::Settings {
                    detail: "settings port is missing or not a number".to_owned(),
                })?;

        let port = u16::try_from(port).map_err(|_| ShareError::Settings {
            detail: format!("settings port out of range: {port}"),
        })?;
        Self::new(port)
    }

    /// Serialize settings to a JSON string.
    pub fn to_json(&self) -> String {
        format!("{{\n  \"port\": {}\n}}\n", self.port)
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self { port: DEFAULT_PORT }
    }
}

/// Validate a port typed by the user.
pub fn validate_port(value: &str) -> Result<u16, ShareError> {
    let trimmed = value.trim();
    let parsed = trimmed
        .parse::<u32>()
        .map_err(|_| ShareError::InvalidPort {
            value: value.to_owned(),
        })?;
    if !(u32::from(MIN_PORT)..=u32::from(MAX_PORT)).contains(&parsed) {
        return Err(ShareError::InvalidPort {
            value: value.to_owned(),
        });
    }
    u16::try_from(parsed).map_err(|_| ShareError::InvalidPort {
        value: value.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_port_is_1024() {
        assert_eq!(Settings::default().port(), 1024);
    }

    #[test]
    fn parses_valid_settings() {
        let settings = Settings::from_json(r#"{"port": 8080}"#).expect("valid settings");
        assert_eq!(settings.port(), 8080);
    }

    #[test]
    fn rejects_missing_port() {
        let result = Settings::from_json(r#"{}"#);
        assert!(matches!(result, Err(ShareError::Settings { .. })));
    }

    #[test]
    fn rejects_invalid_json() {
        let result = Settings::from_json("not json");
        assert!(matches!(result, Err(ShareError::Settings { .. })));
    }

    #[test]
    fn round_trips_settings() {
        let settings = Settings::new(4321).expect("valid port");
        let parsed = Settings::from_json(&settings.to_json()).expect("valid JSON");
        assert_eq!(settings, parsed);
    }

    #[test]
    fn validates_port_text() {
        assert_eq!(validate_port("1024").expect("valid"), 1024);
        assert_eq!(validate_port(" 65535 ").expect("valid"), 65535);
        assert!(validate_port("1023").is_err());
        assert!(validate_port("65536").is_err());
        assert!(validate_port("").is_err());
        assert!(validate_port("abc").is_err());
    }
}
