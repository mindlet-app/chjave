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

/// How a folder is typed, and written in JSON: "/" for the whole store.
pub fn word(folder: &str) -> &str {
    if folder.is_empty() { "/" } else { folder }
}

/// True when the versions of what is at `path` are kept: a shared folder
/// has a history of its own.
pub fn has_history(store: &Store, path: &str) -> bool {
    store
        .space_of(path)
        .is_ok_and(|space| space.repository.exists())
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
