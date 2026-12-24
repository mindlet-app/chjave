//! Telling an entry from a folder, in what was typed.

use chjave_core::store::Store;

/// True when `path` is a folder of the store. A folder that only holds the
/// list of its readers counts: it is ready to receive entries.
pub fn is_folder(store: &Store, path: &str) -> bool {
    let path = path.trim_matches('/');
    // Never `..`, nor a hidden folder such as `.git`.
    let is_name = path
        .split('/')
        .all(|part| !part.is_empty() && !part.starts_with('.'));
    is_name && store.root().join(path).is_dir()
}

/// The entries of `folder` and of its subfolders, sorted.
pub fn entries_in(store: &Store, folder: &str) -> chjave_core::Result<Vec<String>> {
    let prefix = format!("{}/", folder.trim_matches('/'));
    Ok(store
        .entries()?
        .into_iter()
        .map(|entry| entry.path)
        .filter(|path| prefix == "/" || path.starts_with(&prefix))
        .collect())
}
