use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier};
use std::sync::OnceLock;

#[derive(Debug, thiserror::Error)]
pub enum PasswordError {
    #[error("hashing failed: {0}")]
    Hash(String),
}

/// Hash a password with Argon2id and the crate defaults (PHC-encoded parameters).
pub fn hash_password(password: &str) -> Result<String, PasswordError> {
    use rand::RngCore;
    let mut salt = [0u8; 16];
    rand::rng().fill_bytes(&mut salt);
    Argon2::default()
        .hash_password_with_salt(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| PasswordError::Hash(e.to_string()))
}

/// Constant-time verification. Invalid PHC strings are a verification failure, not a panic.
pub fn verify_password(password: &str, phc: &str) -> bool {
    match PasswordHash::new(phc) {
        Ok(parsed) => Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok(),
        Err(_) => false,
    }
}

/// A fixed hash used when the username does not exist, so an unknown account costs
/// the same time as a wrong password (SEC-63).
pub fn dummy_verify(password: &str) {
    static DUMMY: OnceLock<String> = OnceLock::new();
    let hash = DUMMY.get_or_init(|| {
        hash_password("magpie-dummy-password-not-a-real-account")
            .unwrap_or_else(|_| "$argon2id$v=19$m=19456,t=2,p=1$c29tZXNhbHQ$Z2VuZXJhdGVk".into())
    });
    let _ = verify_password(password, hash);
}

/// True when the stored hash no longer matches current Argon2id parameters.
pub fn needs_rehash(phc: &str) -> bool {
    match PasswordHash::new(phc) {
        Ok(parsed) => {
            let default = Argon2::default();
            let expected = format!(
                "m={},t={},p={}",
                default.params().m_cost(),
                default.params().t_cost(),
                default.params().p_cost()
            );
            parsed.algorithm.as_str() != argon2::ARGON2ID_IDENT.as_str()
                || parsed.params.to_string() != expected
        }
        Err(_) => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let hash = hash_password("correct horse battery staple").unwrap();
        assert!(hash.starts_with("$argon2id$"));
        assert!(verify_password("correct horse battery staple", &hash));
        assert!(!verify_password("wrong", &hash));
    }

    #[test]
    fn invalid_hash_is_false_not_panic() {
        assert!(!verify_password("x", "not-a-phc-string"));
        assert!(needs_rehash("not-a-phc-string"));
    }

    #[test]
    fn dummy_is_cheap_to_call() {
        dummy_verify("anything");
    }
}
