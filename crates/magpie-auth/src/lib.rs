//! Authentication and at-rest key management.
//!
//! Password verification uses Argon2id through the RustCrypto `argon2` crate. The
//! at-rest data key never comes from a password hash: a random 32-byte key is
//! wrapped by a password-derived key, so the verifier and the encryption key are
//! independent (IMPLEMENTATION.md §11.17).

pub mod keyring;
pub mod password;
pub mod user;

pub use keyring::{DataKey, KdfParams, Keyring};
pub use user::{AuthError, Backend, Credentials, Role, User};
