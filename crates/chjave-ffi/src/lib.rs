//! The bridge between `chjave-core` and Swift.
//!
//! Thin on purpose. This crate only translates: Rust types that Swift cannot
//! read (`Path`, `io::Error`) become types it can (`String`, `StoreError`).
//! Any real logic belongs in `chjave-core`.

use std::path::Path;

use chjave_core::store;

uniffi::setup_scaffolding!();

/// One entry of the store, such as "mindlet/github".
#[derive(uniffi::Record)]
pub struct Entry {
    /// Full path inside the store: "mindlet/github".
    pub path: String,
    /// Folder part: "mindlet". Empty for an entry at the root.
    pub folder: String,
    /// Last part: "github".
    pub name: String,
}

impl From<store::Entry> for Entry {
    fn from(entry: store::Entry) -> Self {
        Self {
            path: entry.path,
            folder: entry.folder,
            name: entry.name,
        }
    }
}

/// What can go wrong when reading the store.
#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum StoreError {
    /// The store folder is missing or cannot be read.
    #[error("{reason}")]
    Unreadable { reason: String },
}

/// Lists every entry of the password store at `store_path`, sorted by path.
#[uniffi::export]
pub fn list_entries(store_path: String) -> Result<Vec<Entry>, StoreError> {
    let entries =
        store::list_entries(Path::new(&store_path)).map_err(|error| StoreError::Unreadable {
            reason: error.to_string(),
        })?;
    Ok(entries.into_iter().map(Entry::from).collect())
}
