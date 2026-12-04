//! Who can read an entry, said with names.
//!
//! The store only knows key identifiers: the lines of its `.gpg-id` files.
//! GnuPG knows the name written in each key. This module puts the two
//! together, and tells which of those keys is ours (its private half is on
//! this machine).
//!
//! Nothing is decrypted here: listing keys never asks for a passphrase.
//!
//! This belongs in the core one day: the apps need the same answer.

use std::collections::HashMap;

use chjave_core::gpg::Gpg;
use chjave_core::store::Store;

/// Someone an entry is encrypted for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reader {
    /// The key as the store names it: a fingerprint, a key id or an email.
    pub id: String,
    /// The name written in the key, when GnuPG knows this key.
    pub name: Option<String>,
    /// True if the private half of this key is on this machine.
    pub mine: bool,
}

impl Reader {
    /// What to show for this person: the name, or else the key identifier.
    pub fn label(&self) -> &str {
        self.name.as_deref().unwrap_or(&self.id)
    }
}

/// Looks readers up, asking GnuPG only once per key.
pub struct Readers {
    gpg: Option<Gpg>,
    /// The fingerprints of our own keys. Read the first time it is needed.
    mine: Option<Vec<String>>,
    known: HashMap<String, Reader>,
}

impl Readers {
    /// Without GnuPG installed, readers are still listed, by key only.
    pub fn new() -> Self {
        Self {
            gpg: Gpg::find().ok(),
            mine: None,
            known: HashMap::new(),
        }
    }

    /// The readers of `path`, which may be an entry that does not exist
    /// yet. Empty when the store does not say who to encrypt for.
    pub fn of(&mut self, store: &Store, path: &str) -> Vec<Reader> {
        store
            .recipients(path)
            .unwrap_or_default()
            .iter()
            .map(|recipient| self.reader(recipient))
            .collect()
    }

    /// The readers of `path` other than us: who the entry is shared with.
    pub fn others(&mut self, store: &Store, path: &str) -> Vec<String> {
        self.of(store, path)
            .into_iter()
            .filter(|reader| !reader.mine)
            .map(|reader| reader.label().to_string())
            .collect()
    }

    fn reader(&mut self, recipient: &str) -> Reader {
        if let Some(reader) = self.known.get(recipient) {
            return reader.clone();
        }
        let key = self.gpg.as_ref().and_then(|gpg| gpg.public_key(recipient));
        let reader = match key {
            Some(key) => Reader {
                id: recipient.to_string(),
                name: Some(person_name(&key.user_id).to_string()),
                mine: self.my_fingerprints().contains(&key.fingerprint),
            },
            None => Reader {
                id: recipient.to_string(),
                name: None,
                mine: false,
            },
        };
        self.known.insert(recipient.to_string(), reader.clone());
        reader
    }

    fn my_fingerprints(&mut self) -> &[String] {
        let gpg = self.gpg.as_ref();
        self.mine.get_or_insert_with(|| {
            gpg.and_then(|gpg| gpg.secret_keys().ok())
                .unwrap_or_default()
                .into_iter()
                .map(|key| key.fingerprint)
                .collect()
        })
    }
}

/// "Ada Example (work) <ada@example.com>" is "Ada Example". A key with an
/// email only keeps the email.
pub fn person_name(user_id: &str) -> &str {
    let name = user_id.split(['<', '(']).next().unwrap_or_default().trim();
    if name.is_empty() {
        user_id.trim().trim_matches(['<', '>'])
    } else {
        name
    }
}

/// The short form of a fingerprint people compare by eye: its last 16
/// characters, in groups of four. "A828 3691 723D CDD4".
pub fn key_id(fingerprint: &str) -> String {
    let characters: Vec<char> = fingerprint.chars().collect();
    let last = &characters[characters.len().saturating_sub(16)..];
    last.chunks(4)
        .map(|group| group.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_name_of_a_user_id() {
        assert_eq!(person_name("Ada Example <ada@example.com>"), "Ada Example");
        assert_eq!(
            person_name("Ada Example (work) <ada@example.com>"),
            "Ada Example"
        );
        assert_eq!(person_name("<ada@example.com>"), "ada@example.com");
        assert_eq!(person_name("ada"), "ada");
    }

    #[test]
    fn shortens_a_fingerprint() {
        assert_eq!(
            key_id("0123456789ABCDEF01234567A8283691723DCDD4"),
            "A828 3691 723D CDD4"
        );
        assert_eq!(key_id("ABCD"), "ABCD");
    }

    #[test]
    fn a_reader_without_a_known_key_shows_its_identifier() {
        let reader = Reader {
            id: "51C077E29B4F1A6D".to_string(),
            name: None,
            mine: false,
        };
        assert_eq!(reader.label(), "51C077E29B4F1A6D");
    }
}
