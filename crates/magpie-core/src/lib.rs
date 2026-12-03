//! Core types shared by every Magpie crate: configuration, selector detection,
//! identifiers, time and timezone helpers.

pub mod config;
pub mod greeting;
pub mod ids;
pub mod intake;
pub mod selector;
pub mod time;

pub use config::{Config, ConfigError, TrustProxy};
pub use intake::{Field, FieldKind, RecordKind, Values};
pub use selector::{detect, identity_capable, normalize, SelectorType};
