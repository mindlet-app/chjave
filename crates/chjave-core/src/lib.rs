//! Everything Chjave knows how to do, with no interface.
//!
//! The command line and the apps are thin layers over this crate.

pub mod audit;
pub mod change;
pub mod dev;
pub mod error;
pub mod generate;
pub mod git;
pub mod gpg;
pub mod health;
pub mod import;
pub mod otp;
pub mod search;
pub mod secret;
pub mod share;
pub mod store;
pub mod usage;

pub use error::{Error, Result};

/// The version of this crate, for an "about" screen or a diagnostic.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
