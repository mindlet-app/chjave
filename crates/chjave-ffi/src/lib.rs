//! The bridge between `chjave-core` and Swift.
//!
//! Thin on purpose. This crate only translates: Rust types that Swift cannot
//! read (`Path`, `io::Error`) become types it can (`String`, `StoreError`).
//! Any real logic belongs in `chjave-core`.

use std::path::Path;

use chjave_core::{search, store};

uniffi::setup_scaffolding!();

/// One entry of the store, such as "mindlet/github".
#[derive(Clone, uniffi::Record)]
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

impl From<Entry> for store::Entry {
    fn from(entry: Entry) -> Self {
        Self {
            path: entry.path,
            folder: entry.folder,
            name: entry.name,
        }
    }
}

/// An entry that matches a search.
#[derive(uniffi::Record)]
pub struct SearchHit {
    pub entry: Entry,
    /// Which characters of `entry.name` were found, counted in Unicode
    /// scalars from the start of the name. This is what a list highlights.
    pub name_positions: Vec<u32>,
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

/// Keeps the entries that match `query`, best first. An empty query keeps
/// everything, in the order given.
#[uniffi::export]
pub fn search_entries(entries: Vec<Entry>, query: String) -> Vec<SearchHit> {
    let entries: Vec<store::Entry> = entries.into_iter().map(store::Entry::from).collect();
    search::search(&entries, &query)
        .into_iter()
        .map(|hit| SearchHit {
            name_positions: hit.name_positions().into_iter().map(|p| p as u32).collect(),
            entry: hit.entry.into(),
        })
        .collect()
}
