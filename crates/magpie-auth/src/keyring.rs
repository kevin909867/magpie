//! Envelope encryption for data at rest.
//!
//! Key hierarchy:
//!   password --Argon2id(salt_k)--> KEK --XChaCha20-Poly1305--> wrapped DEK
//!   DEK --HKDF(info)--> subkeys for the database, files and secrets.
//!
//! The password verifier stored in `users.password_hash` is never key material.

use std::path::Path;

use base64::{engine::general_purpose::STANDARD as B64, Engine};
use chacha20poly1305::{
    aead::{Aead, Payload},
    KeyInit, XChaCha20Poly1305, XNonce,
};
use hkdf::Hkdf;
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use zeroize::{Zeroize, Zeroizing};

const KEYRING_VERSION: u32 = 1;
const NONCE_LEN: usize = 24;
const KEY_LEN: usize = 32;

#[derive(Debug, thiserror::Error)]
pub enum KeyringError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("key derivation failed")]
    Kdf,
    #[error("wrong password or corrupted keyring")]
    Unwrap,
    #[error("keyring is missing or malformed")]
    Malformed,
    #[error("encryption failed")]
    Encrypt,
    #[error("decryption failed")]
    Decrypt,
}

/// Argon2id cost parameters for the key-encryption key.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct KdfParams {
    pub m_cost_kib: u32,
    pub t_cost: u32,
    pub p_cost: u32,
}

impl Default for KdfParams {
    fn default() -> Self {
        // 64 MiB, 3 passes, 4 lanes: deliberately heavier than the login verifier.
        Self {
            m_cost_kib: 65_536,
            t_cost: 3,
            p_cost: 4,
        }
    }
}

impl KdfParams {
    /// Cheap parameters for tests only.
    pub fn testing() -> Self {
        Self {
            m_cost_kib: 8_192,
            t_cost: 1,
            p_cost: 1,
        }
    }

    fn derive(
        &self,
        password: &str,
        salt: &[u8],
    ) -> Result<Zeroizing<[u8; KEY_LEN]>, KeyringError> {
        let params = argon2::Params::new(self.m_cost_kib, self.t_cost, self.p_cost, Some(KEY_LEN))
            .map_err(|_| KeyringError::Kdf)?;
        let argon =
            argon2::Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, params);
        let mut out = Zeroizing::new([0u8; KEY_LEN]);
        argon
            .hash_password_into(password.as_bytes(), salt, out.as_mut())
            .map_err(|_| KeyringError::Kdf)?;
        Ok(out)
    }
}

/// A decrypted data key. Zeroized on drop and never formatted.
pub struct DataKey([u8; KEY_LEN]);

impl DataKey {
    pub fn from_bytes(bytes: [u8; KEY_LEN]) -> Self {
        Self(bytes)
    }

    pub fn random() -> Self {
        use rand::RngCore;
        let mut key = [0u8; KEY_LEN];
        rand::rng().fill_bytes(&mut key);
        Self(key)
    }

    pub fn as_bytes(&self) -> &[u8; KEY_LEN] {
        &self.0
    }

    /// Derive a purpose-bound subkey. Contexts are constants in this crate.
    pub fn subkey(&self, info: &[u8]) -> Zeroizing<[u8; KEY_LEN]> {
        let hk = Hkdf::<Sha256>::new(None, &self.0);
        let mut out = Zeroizing::new([0u8; KEY_LEN]);
        hk.expand(info, out.as_mut())
            .expect("32-byte HKDF output is always valid");
        out
    }
}

impl Drop for DataKey {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

impl std::fmt::Debug for DataKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DataKey([redacted])")
    }
}

fn seal(key: &[u8; KEY_LEN], aad: &[u8], plaintext: &[u8]) -> Result<Vec<u8>, KeyringError> {
    use rand::RngCore;
    let cipher = XChaCha20Poly1305::new(key.into());
    let mut nonce = [0u8; NONCE_LEN];
    rand::rng().fill_bytes(&mut nonce);
    let ciphertext = cipher
        .encrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: plaintext,
                aad,
            },
        )
        .map_err(|_| KeyringError::Encrypt)?;
    let mut out = Vec::with_capacity(NONCE_LEN + ciphertext.len());
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&ciphertext);
    Ok(out)
}

fn open(key: &[u8; KEY_LEN], aad: &[u8], sealed: &[u8]) -> Result<Vec<u8>, KeyringError> {
    if sealed.len() < NONCE_LEN + 16 {
        return Err(KeyringError::Malformed);
    }
    let (nonce, body) = sealed.split_at(NONCE_LEN);
    let cipher = XChaCha20Poly1305::new(key.into());
    cipher
        .decrypt(XNonce::from_slice(nonce), Payload { msg: body, aad })
        .map_err(|_| KeyringError::Decrypt)
}

/// On-disk keyring: salts and wrapped keys only. Contains no usable secret on its own.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Keyring {
    pub version: u32,
    pub created_at: i64,
    pub kdf: KdfParams,
    /// base64 16-byte salt for the KEK derivation.
    pub salt: String,
    /// base64 nonce||ciphertext of the wrapped data key.
    pub wrapped_dek: String,
    /// base64 nonce||ciphertext of the data key under the recovery key.
    pub recovery_wrapped_dek: String,
}

impl Keyring {
    /// Create a new keyring. Returns the recovery key exactly once, for the user to store.
    pub fn create(
        password: &str,
        params: KdfParams,
        now: i64,
    ) -> Result<(Self, DataKey, String), KeyringError> {
        use rand::RngCore;
        let mut salt = [0u8; 16];
        rand::rng().fill_bytes(&mut salt);

        let dek = DataKey::random();
        let kek = params.derive(password, &salt)?;
        let wrapped = seal(&kek, b"magpie/dek/v1", dek.as_bytes())?;

        let mut recovery = [0u8; KEY_LEN];
        rand::rng().fill_bytes(&mut recovery);
        let recovery_key = B64.encode(recovery);
        let recovery_wrapped = seal(&recovery, b"magpie/recovery/v1", dek.as_bytes())?;

        let keyring = Self {
            version: KEYRING_VERSION,
            created_at: now,
            kdf: params,
            salt: B64.encode(salt),
            wrapped_dek: B64.encode(wrapped),
            recovery_wrapped_dek: B64.encode(recovery_wrapped),
        };
        Ok((keyring, dek, recovery_key))
    }

    fn salt_bytes(&self) -> Result<Vec<u8>, KeyringError> {
        B64.decode(&self.salt).map_err(|_| KeyringError::Malformed)
    }

    pub fn unlock(&self, password: &str) -> Result<DataKey, KeyringError> {
        if self.version != KEYRING_VERSION {
            return Err(KeyringError::Malformed);
        }
        let salt = self.salt_bytes()?;
        let kek = self.kdf.derive(password, &salt)?;
        let wrapped = B64
            .decode(&self.wrapped_dek)
            .map_err(|_| KeyringError::Malformed)?;
        let plain = open(&kek, b"magpie/dek/v1", &wrapped).map_err(|_| KeyringError::Unwrap)?;
        let bytes: [u8; KEY_LEN] = plain.try_into().map_err(|_| KeyringError::Malformed)?;
        Ok(DataKey::from_bytes(bytes))
    }

    pub fn unlock_recovery(&self, recovery_key: &str) -> Result<DataKey, KeyringError> {
        let key = B64
            .decode(recovery_key.trim())
            .map_err(|_| KeyringError::Unwrap)?;
        let key: [u8; KEY_LEN] = key.try_into().map_err(|_| KeyringError::Unwrap)?;
        let wrapped = B64
            .decode(&self.recovery_wrapped_dek)
            .map_err(|_| KeyringError::Malformed)?;
        let plain =
            open(&key, b"magpie/recovery/v1", &wrapped).map_err(|_| KeyringError::Unwrap)?;
        let bytes: [u8; KEY_LEN] = plain.try_into().map_err(|_| KeyringError::Malformed)?;
        Ok(DataKey::from_bytes(bytes))
    }

    /// Re-wrap the same data key under a new password. No database rekey is needed.
    pub fn rewrap(&mut self, old_password: &str, new_password: &str) -> Result<(), KeyringError> {
        let dek = self.unlock(old_password)?;
        let kek = self.kdf.derive(new_password, &self.salt_bytes()?)?;
        let wrapped = seal(&kek, b"magpie/dek/v1", dek.as_bytes())?;
        self.wrapped_dek = B64.encode(wrapped);
        Ok(())
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    pub fn load(path: &Path) -> Result<Option<Self>, KeyringError> {
        match std::fs::read_to_string(path) {
            Ok(text) => Ok(Some(serde_json::from_str(&text)?)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(KeyringError::Io(e)),
        }
    }

    /// Atomic write: temp file, fsync, rename, mode 0600.
    pub fn save(&self, path: &Path) -> Result<(), KeyringError> {
        use std::io::Write;
        let tmp = path.with_extension("json.tmp");
        {
            let mut options = std::fs::OpenOptions::new();
            options.write(true).create(true).truncate(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            let mut file = options.open(&tmp)?;
            file.write_all(self.to_json().as_bytes())?;
            file.sync_all()?;
        }
        std::fs::rename(&tmp, path)?;
        Ok(())
    }
}

/// Encrypt a secret value with the `secrets` subkey. AAD binds the secret name.
pub fn seal_secret(dek: &DataKey, name: &str, value: &str) -> Result<Vec<u8>, KeyringError> {
    let key = dek.subkey(b"magpie/secrets/v1");
    seal(&key, name.as_bytes(), value.as_bytes())
}

pub fn open_secret(dek: &DataKey, name: &str, sealed: &[u8]) -> Result<String, KeyringError> {
    let key = dek.subkey(b"magpie/secrets/v1");
    let plain = open(&key, name.as_bytes(), sealed)?;
    String::from_utf8(plain).map_err(|_| KeyringError::Decrypt)
}

/// File encryption used for evidence and identity photos: XChaCha20-Poly1305 with a
/// per-file key derived from the DEK and the plaintext hash (IMPLEMENTATION.md §11.17).
pub fn encrypt_bytes(
    dek: &DataKey,
    context: &[u8],
    plaintext: &[u8],
) -> Result<Vec<u8>, KeyringError> {
    let key = dek.subkey(context);
    seal(&key, context, plaintext)
}

pub fn decrypt_bytes(
    dek: &DataKey,
    context: &[u8],
    sealed: &[u8],
) -> Result<Vec<u8>, KeyringError> {
    let key = dek.subkey(context);
    open(&key, context, sealed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unlock_with_password_and_recovery() {
        let (keyring, dek, recovery) =
            Keyring::create("hunter2-long-enough", KdfParams::testing(), 1).unwrap();
        let via_password = keyring.unlock("hunter2-long-enough").unwrap();
        assert_eq!(via_password.as_bytes(), dek.as_bytes());
        assert!(keyring.unlock("wrong password").is_err());

        let via_recovery = keyring.unlock_recovery(&recovery).unwrap();
        assert_eq!(via_recovery.as_bytes(), dek.as_bytes());
        assert!(keyring.unlock_recovery("bm90LWEta2V5").is_err());
    }

    #[test]
    fn rewrap_keeps_the_data_key() {
        let (mut keyring, dek, _) =
            Keyring::create("old-password-123", KdfParams::testing(), 1).unwrap();
        keyring
            .rewrap("old-password-123", "new-password-456")
            .unwrap();
        assert!(keyring.unlock("old-password-123").is_err());
        let unlocked = keyring.unlock("new-password-456").unwrap();
        assert_eq!(unlocked.as_bytes(), dek.as_bytes());
    }

    #[test]
    fn secret_and_file_round_trip_bind_context() {
        let dek = DataKey::random();
        let sealed = seal_secret(&dek, "SHODAN_API_KEY", "abc123").unwrap();
        assert_eq!(
            open_secret(&dek, "SHODAN_API_KEY", &sealed).unwrap(),
            "abc123"
        );
        assert!(open_secret(&dek, "OTHER_KEY", &sealed).is_err());

        let ctx = b"magpie/files/v1:deadbeef";
        let file = encrypt_bytes(&dek, ctx, b"photo bytes").unwrap();
        assert_eq!(decrypt_bytes(&dek, ctx, &file).unwrap(), b"photo bytes");
        assert!(decrypt_bytes(&dek, b"other-context", &file).is_err());
    }

    #[test]
    fn keyring_never_renders_the_key() {
        let dek = DataKey::random();
        assert_eq!(format!("{dek:?}"), "DataKey([redacted])");
    }

    #[test]
    fn saves_and_loads_with_owner_only_permissions() {
        let dir = std::env::temp_dir().join(format!("magpie-keyring-{}", uuid::Uuid::now_v7()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("keyring.json");
        let (keyring, _, _) = Keyring::create("password-12345", KdfParams::testing(), 1).unwrap();
        keyring.save(&path).unwrap();
        let loaded = Keyring::load(&path).unwrap().unwrap();
        assert_eq!(loaded.wrapped_dek, keyring.wrapped_dek);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
        std::fs::remove_dir_all(&dir).ok();
    }
}
