use crate::error::ShareError;
use serde::{Deserialize, Serialize};

/// Authentication configuration stored in settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthConfig {
    /// Argon2 password hash, empty means no password set.
    pub password_hash: String,
    /// Secret key for signing session tokens. Rotated on password change.
    pub session_secret: String,
}

impl AuthConfig {
    /// Create a new auth config with no password.
    pub fn new() -> Self {
        Self {
            password_hash: String::new(),
            session_secret: generate_session_secret(),
        }
    }

    /// Check if a password is set.
    pub fn has_password(&self) -> bool {
        !self.password_hash.is_empty()
    }

    /// Verify a password against the stored hash.
    pub fn verify_password(&self, password: &str) -> Result<bool, ShareError> {
        if self.password_hash.is_empty() {
            return Ok(false);
        }
        verify_password_hash(password, &self.password_hash)
    }

    /// Create a new auth config with the given password.
    pub fn with_password(password: &str) -> Result<Self, ShareError> {
        let password_hash = hash_password(password)?;
        Ok(Self {
            password_hash,
            session_secret: generate_session_secret(),
        })
    }

    /// Change the password and rotate the session secret.
    pub fn change_password(&self, new_password: &str) -> Result<Self, ShareError> {
        let password_hash = hash_password(new_password)?;
        Ok(Self {
            password_hash,
            session_secret: generate_session_secret(),
        })
    }

    /// Remove the password (disable auth).
    pub fn remove_password(&self) -> Self {
        Self {
            password_hash: String::new(),
            session_secret: generate_session_secret(),
        }
    }

    /// Short fingerprint of the session secret, safe to embed in a token.
    ///
    /// A token is valid only while its fingerprint matches the current secret,
    /// so rotating the secret invalidates every existing session.
    pub fn session_fingerprint(&self) -> String {
        use base64::Engine;
        use hmac::{Hmac, Mac};
        use sha2::Sha256;

        // HMAC over a constant with the secret as the key derives a stable,
        // one-way identifier that does not reveal the secret itself.
        let mut mac = Hmac::<Sha256>::new_from_slice(self.session_secret.as_bytes())
            .expect("hmac accepts any key length");
        mac.update(b"local-share-session-fingerprint");
        let bytes = mac.finalize().into_bytes();
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(&bytes[..16])
    }
}

impl Default for AuthConfig {
    fn default() -> Self {
        Self::new()
    }
}

/// Hash a password using Argon2.
fn hash_password(password: &str) -> Result<String, ShareError> {
    use argon2::{
        password_hash::{rand_core::OsRng, PasswordHasher, SaltString},
        Argon2,
    };
    let salt = SaltString::generate(&mut OsRng);
    let argon2 = Argon2::default();
    argon2
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|e| ShareError::Internal {
            detail: format!("password hashing failed: {e}"),
        })
}

/// Verify a password against an Argon2 hash.
fn verify_password_hash(password: &str, hash: &str) -> Result<bool, ShareError> {
    use argon2::{
        password_hash::{PasswordHash, PasswordVerifier},
        Argon2,
    };
    let parsed_hash = PasswordHash::new(hash).map_err(|e| ShareError::Internal {
        detail: format!("invalid password hash: {e}"),
    })?;
    Ok(Argon2::default()
        .verify_password(password.as_bytes(), &parsed_hash)
        .is_ok())
}

/// Generate a random session secret.
fn generate_session_secret() -> String {
    use base64::Engine;
    use rand::RngCore;
    let mut bytes = [0u8; 32];
    rand::rng().fill_bytes(&mut bytes);
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

/// Session token claims.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SessionClaims {
    /// Session creation timestamp (seconds since epoch).
    pub iat: u64,
    /// Session expiry timestamp (seconds since epoch).
    pub exp: u64,
    /// Session secret version at creation time.
    pub secret_version: String,
}

impl SessionClaims {
    /// Create a new session claim valid for the given duration.
    pub fn new(secret_version: String, ttl_seconds: u64) -> Self {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        Self {
            iat: now,
            exp: now + ttl_seconds,
            secret_version,
        }
    }

    /// Check if the session is still valid.
    pub fn is_valid(&self) -> bool {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        now < self.exp
    }
}

/// Session token encoding/decoding.
pub struct SessionToken;

impl SessionToken {
    /// Encode claims into a signed token: `payload.signature`.
    pub fn encode(claims: &SessionClaims, secret: &str) -> Result<String, ShareError> {
        use base64::Engine;
        use hmac::{Hmac, Mac};
        use sha2::Sha256;

        let payload = serde_json::to_vec(claims).map_err(|e| ShareError::Internal {
            detail: format!("token encoding failed: {e}"),
        })?;
        let payload = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(&payload);

        let key: Hmac<Sha256> =
            Hmac::new_from_slice(secret.as_bytes()).map_err(|e| ShareError::Internal {
                detail: format!("invalid hmac key: {e}"),
            })?;
        let signature = sign_token(&key, payload.as_bytes())?;
        Ok(format!("{payload}.{signature}"))
    }

    /// Decode and verify a token with the secret.
    pub fn decode(token: &str, secret: &str) -> Result<SessionClaims, ShareError> {
        use base64::Engine;
        use hmac::{Hmac, Mac};
        use sha2::Sha256;

        let (payload, signature) = token.split_once('.').ok_or_else(|| ShareError::Internal {
            detail: "token is malformed".to_owned(),
        })?;

        let key: Hmac<Sha256> =
            Hmac::new_from_slice(secret.as_bytes()).map_err(|e| ShareError::Internal {
                detail: format!("invalid hmac key: {e}"),
            })?;
        let expected = sign_token(&key, payload.as_bytes())?;
        if !constant_time_eq(signature.as_bytes(), expected.as_bytes()) {
            return Err(ShareError::Internal {
                detail: "token signature is invalid".to_owned(),
            });
        }

        let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .decode(payload)
            .map_err(|e| ShareError::Internal {
                detail: format!("token payload is invalid: {e}"),
            })?;
        serde_json::from_slice(&bytes).map_err(|e| ShareError::Internal {
            detail: format!("token claims are invalid: {e}"),
        })
    }
}

fn sign_token(key: &hmac::Hmac<sha2::Sha256>, data: &[u8]) -> Result<String, ShareError> {
    use base64::Engine;
    use hmac::Mac;

    let mut mac = key.clone();
    mac.update(data);
    let bytes = mac.finalize().into_bytes();
    Ok(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes))
}

/// Compare two byte slices without leaking timing information.
fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut diff = 0u8;
    for (a, b) in left.iter().zip(right.iter()) {
        diff |= a ^ b;
    }
    diff == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auth_config_default_has_no_password() {
        let config = AuthConfig::default();
        assert!(!config.has_password());
    }

    #[test]
    fn auth_config_with_password_works() {
        let config = AuthConfig::with_password("test123").expect("valid password");
        assert!(config.has_password());
        assert!(config.verify_password("test123").expect("verify"));
        assert!(!config.verify_password("wrong").expect("verify"));
    }

    #[test]
    fn change_password_rotates_secret() {
        let config = AuthConfig::with_password("old").expect("valid");
        let old_secret = config.session_secret.clone();

        let new_config = config.change_password("new").expect("change");
        assert_ne!(old_secret, new_config.session_secret);
        assert!(new_config.verify_password("new").expect("verify"));
        assert!(!new_config.verify_password("old").expect("verify"));
    }

    #[test]
    fn remove_password_clears_hash_and_rotates_secret() {
        let config = AuthConfig::with_password("test").expect("valid");
        let old_secret = config.session_secret.clone();

        let new_config = config.remove_password();
        assert!(!new_config.has_password());
        assert_ne!(old_secret, new_config.session_secret);
    }

    #[test]
    fn session_token_roundtrip() {
        let secret = "test-secret";
        let claims = SessionClaims::new("v1".to_owned(), 3600);
        let token = SessionToken::encode(&claims, secret).expect("encode");
        let decoded = SessionToken::decode(&token, secret).expect("decode");
        assert_eq!(claims.iat, decoded.iat);
        assert_eq!(claims.exp, decoded.exp);
        assert_eq!(claims.secret_version, decoded.secret_version);
    }

    #[test]
    fn session_token_invalid_secret_fails() {
        let claims = SessionClaims::new("v1".to_owned(), 3600);
        let token = SessionToken::encode(&claims, "secret1").expect("encode");
        assert!(SessionToken::decode(&token, "secret2").is_err());
    }

    #[test]
    fn session_token_tampered_fails() {
        let claims = SessionClaims::new("v1".to_owned(), 3600);
        let mut token = SessionToken::encode(&claims, "secret").expect("encode");
        // Tamper with the token
        token.push('x');
        assert!(SessionToken::decode(&token, "secret").is_err());
    }
}
