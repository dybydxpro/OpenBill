use argon2::Argon2;
use argon2::password_hash::{PasswordHasher, PasswordVerifier, phc::PasswordHash};

use crate::libraries::{CoreError, Result};

pub(crate) struct SecretHasher;

impl SecretHasher {
    pub(crate) fn hash(secret: &str) -> Result<String> {
        Argon2::default()
            .hash_password(secret.as_bytes())
            .map(|h| h.to_string())
            .map_err(|e| CoreError::Crypto(e.to_string()))
    }

    pub(crate) fn verify(secret: &str, phc: &str) -> Result<bool> {
        let parsed = PasswordHash::new(phc).map_err(|e| CoreError::Crypto(e.to_string()))?;
        Ok(Argon2::default()
            .verify_password(secret.as_bytes(), &parsed)
            .is_ok())
    }
}
