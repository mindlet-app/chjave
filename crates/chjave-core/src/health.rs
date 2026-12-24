//! A look at everything Chjave depends on: GnuPG, the store, the key, Git.
//!
//! `inspect` never fails and never asks for a passphrase. It reports facts;
//! the interfaces decide what is fine, what deserves a warning, and how to
//! say it.

use std::path::{Path, PathBuf};

use crate::git::{Repository, SyncStatus};
use crate::gpg::{Gpg, Key};
use crate::store::Store;

#[derive(Debug, Clone, Default)]
pub struct Health {
    /// Where `gpg` is, if it is installed.
    pub gpg_program: Option<PathBuf>,
    pub gpg_version: Option<String>,
    pub git_found: bool,
    pub git_version: Option<String>,

    pub store_path: PathBuf,
    pub store_exists: bool,
    pub entry_count: usize,

    /// The keys the store is encrypted for, as written in its `.gpg-id`.
    pub recipients: Vec<String>,
    /// Every key pair whose private half is on this machine.
    pub secret_keys: Vec<Key>,
    /// Those of `secret_keys` that can open the store, or a folder of it:
    /// someone a folder was shared with has their place in the store too.
    pub usable_keys: Vec<Key>,

    pub sync: SyncStatus,
}

pub fn inspect(store_path: &Path) -> Health {
    let mut health = Health {
        store_path: store_path.to_path_buf(),
        ..Health::default()
    };

    let gpg = Gpg::find().ok();
    if let Some(gpg) = &gpg {
        health.gpg_program = Some(gpg.program().to_path_buf());
        health.gpg_version = gpg.version().ok();
        health.secret_keys = gpg.secret_keys().unwrap_or_default();
    }

    let mut readers = Vec::new();
    if let Ok(store) = Store::open(store_path) {
        health.store_exists = true;
        health.entry_count = store.entries().map_or(0, |entries| entries.len());
        // A name that cannot exist as an entry: this reads the root `.gpg-id`.
        health.recipients = store.recipients("x").unwrap_or_default();
        for (folder, _) in store.id_files().unwrap_or_default() {
            readers.extend(
                store
                    .folder_recipients(&folder)
                    .map_or(Vec::new(), |(_, keys)| keys),
            );
        }
    }
    health.usable_keys = health
        .secret_keys
        .iter()
        .filter(|key| readers.iter().any(|recipient| names(recipient, key)))
        .cloned()
        .collect();

    if let Ok(repository) = Repository::at(store_path) {
        health.git_found = true;
        health.git_version = repository
            .version()
            .ok()
            .filter(|version| !version.is_empty());
        health.sync = repository.status().unwrap_or_default();
    }
    health
}

/// True if `recipient`, a line of `.gpg-id`, designates `key`. It can be a
/// fingerprint, the end of one (a key id), or part of the name or email.
fn names(recipient: &str, key: &Key) -> bool {
    let compact: String = recipient
        .trim_start_matches("0x")
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    let is_hex = compact.len() >= 8 && compact.chars().all(|c| c.is_ascii_hexdigit());
    if is_hex {
        key.fingerprint
            .to_ascii_uppercase()
            .ends_with(&compact.to_ascii_uppercase())
    } else {
        key.user_id
            .to_lowercase()
            .contains(&recipient.trim().to_lowercase())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key() -> Key {
        Key {
            fingerprint: "0123456789ABCDEF0123A8283691723DCDD4".to_string(),
            user_id: "Ada Example <ada@example.com>".to_string(),
            created: None,
            expires: None,
            algorithm: String::new(),
        }
    }

    #[test]
    fn a_recipient_can_be_a_fingerprint_an_id_or_an_email() {
        assert!(names("0123456789ABCDEF0123A8283691723DCDD4", &key()));
        assert!(names("a8283691723dcdd4", &key()));
        assert!(names("0xA8283691723DCDD4", &key()));
        assert!(names("ada@example.com", &key()));
        assert!(!names("FFFFFFFFFFFFFFFF", &key()));
        assert!(!names("bob@example.com", &key()));
    }

    #[test]
    fn a_missing_store_is_reported_not_raised() {
        let health = inspect(Path::new("/nowhere/chjave-missing-store"));
        assert!(!health.store_exists);
        assert_eq!(health.entry_count, 0);
    }
}
