//! Everything Chjave knows how to do, with no interface.
//!
//! The command line and the apps are thin layers over this crate.

pub mod attachment;
pub mod audit;
pub mod backend;
pub mod change;
pub mod clock;
pub mod crypto;
pub mod dev;
pub mod error;
pub mod expand;
pub mod files;
pub mod generate;
pub mod git;
pub mod github;
pub mod gpg;
pub mod health;
pub mod import;
pub mod keys;
pub mod offer;
#[cfg(feature = "native")]
pub mod openpgp;
pub mod otp;
pub mod overview;
pub mod search;
pub mod secret;
pub mod share;
pub mod site;
pub mod space;
#[cfg(feature = "native")]
pub mod ssh;
pub mod store;
pub mod text;
pub mod usage;

pub use error::{Error, Result};

/// The version of this crate, for an "about" screen or a diagnostic.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
