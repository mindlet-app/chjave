//! Who can read an entry, said with names.
//!
//! [`chjave_core::share`] tells who they are; a name was written by whoever
//! made the key, so it is made safe to print here. Nothing is decrypted:
//! listing keys never asks for a passphrase.

use chjave_core::keys::KnownKeys;
use chjave_core::share::{self, Person};
use chjave_core::store::Store;

use crate::style::clean;

/// What to call someone, on one line of a terminal.
pub fn name(person: &Person) -> String {
    clean(&person.name())
}

/// The readers of `path`, which may be an entry that does not exist yet.
/// Empty when the store does not say who to encrypt for.
pub fn names(store: &Store, known: &KnownKeys, path: &str) -> Vec<String> {
    let readers = share::readers(store, known, path).unwrap_or_default();
    readers.iter().map(name).collect()
}

/// The readers of `path` other than you: who the entry is shared with.
pub fn others(store: &Store, known: &KnownKeys, path: &str) -> Vec<String> {
    let readers = share::readers(store, known, path).unwrap_or_default();
    let others = readers.iter().filter(|person| !person.is_mine);
    others.map(name).collect()
}
