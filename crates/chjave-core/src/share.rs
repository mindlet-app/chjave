//! Sharing a folder: who can decrypt it, and changing that.
//!
//! With `pass`, a folder is shared by listing several keys in its
//! `.gpg-id`: every entry is encrypted for each of them. Adding someone
//! means encrypting every entry again, for one more key. Taking someone
//! off protects what is written next, not what they already read: their
//! copy of the repository still opens with their key. The commit that
//! takes them off names the passwords to change, and the health check
//! follows them until they are.

use crate::Result;
use crate::error::Error;
use crate::gpg::{Gpg, Key};
use crate::store::Store;

/// Someone a folder is encrypted for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    /// As written in `.gpg-id`: a fingerprint, an id, an address.
    pub recipient: String,
    /// What GnuPG knows of the key. None when it does not know it.
    pub key: Option<Key>,
    /// When one of your keys certified it, Unix time: the day its
    /// fingerprint was checked with its owner, on this Mac.
    pub certified: Option<u64>,
    /// The private half is on this Mac.
    pub is_mine: bool,
}

impl Person {
    /// The name to say: the key's, else what `.gpg-id` says.
    pub fn name(&self) -> String {
        self.key
            .as_ref()
            .map(|key| key.name().to_string())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| self.recipient.clone())
    }
}

/// Who can decrypt a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sharing {
    pub folder: String,
    /// The folder whose `.gpg-id` decides: `folder` itself, one above it,
    /// or "" for the root of the store.
    pub decided_by: String,
    pub people: Vec<Person>,
}

/// Who can decrypt `folder` ("" for the root).
pub fn sharing(store: &Store, gpg: &Gpg, folder: &str) -> Result<Sharing> {
    let (decided_by, recipients) = store.folder_recipients(folder)?;
    let people = recipients
        .into_iter()
        .map(|recipient| {
            let key = gpg.public_key(&recipient);
            let fingerprint = key
                .as_ref()
                .map_or(recipient.clone(), |key| key.fingerprint.clone());
            Person {
                certified: key.as_ref().and_then(|_| gpg.certified(&fingerprint)),
                is_mine: gpg.has_secret_key(&fingerprint),
                key,
                recipient,
            }
        })
        .collect();
    Ok(Sharing {
        folder: folder.to_string(),
        decided_by,
        people,
    })
}

/// Adds the key `fingerprint`, found in `data` (an exported public key), to
/// the people of `folder`: GnuPG learns the key, records that you checked
/// it, then every entry of the folder is encrypted again. One commit.
/// Returns how many entries were encrypted again.
///
/// Someone already in the list, whose key this Mac does not have: the key
/// is learned, nothing is encrypted again. That is the case of whoever
/// receives a shared folder: they read it at once, but cannot write in it
/// before they have the keys of the others.
///
/// Call it only once the fingerprint was read aloud by its owner: that is
/// what proves the key is theirs.
pub fn add(
    store: &Store,
    gpg: &Gpg,
    folder: &str,
    data: &[u8],
    fingerprint: &str,
) -> Result<usize> {
    let offered = gpg.read_keys(data)?;
    let key = offered
        .into_iter()
        .find(|key| key.fingerprint.eq_ignore_ascii_case(fingerprint))
        .ok_or(Error::NoKeyFound)?;
    gpg.import_public(data)?;
    if gpg.certified(&key.fingerprint).is_none() && !gpg.has_secret_key(&key.fingerprint) {
        gpg.certify(&key.fingerprint)?;
    }
    let (_, mut recipients) = store.folder_recipients(folder)?;
    let known = recipients.iter().any(|recipient| {
        gpg.public_key(recipient)
            .is_some_and(|known| known.fingerprint == key.fingerprint)
    });
    if known {
        return Ok(0);
    }
    recipients.push(key.fingerprint.clone());
    let message = format!("Share {} with {}", folder_word(folder), key.name());
    store.reencrypt(folder, &recipients, &message)
}

/// Takes `recipient` (as written in `.gpg-id`) off `folder`, then encrypts
/// every entry again for the others. The commit lists `to_change`, the
/// passwords the person could read and that should change on their sites.
/// Refuses to take off the last key whose private half is here.
pub fn remove(
    store: &Store,
    gpg: &Gpg,
    folder: &str,
    recipient: &str,
    to_change: &[String],
) -> Result<usize> {
    let (_, recipients) = store.folder_recipients(folder)?;
    let remaining: Vec<String> = recipients
        .iter()
        .filter(|kept| kept.as_str() != recipient)
        .cloned()
        .collect();
    if remaining.len() == recipients.len() {
        return Err(Error::NoKeyFound);
    }
    if !remaining.iter().any(|kept| gpg.has_secret_key(kept)) {
        return Err(Error::LastOwnKey);
    }
    let name = gpg
        .public_key(recipient)
        .map(|key| key.name().to_string())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| recipient.to_string());
    let mut message = format!("Unshare {} from {name}", folder_word(folder));
    if !to_change.is_empty() {
        message.push_str("\n\n");
        let lines: Vec<String> = to_change
            .iter()
            .map(|path| format!("Change {path}"))
            .collect();
        message.push_str(&lines.join("\n"));
    }
    store.reencrypt(folder, &remaining, &message)
}

/// How a folder is written in a commit message: "/" for the root.
fn folder_word(folder: &str) -> &str {
    let folder = folder.trim_matches('/');
    if folder.is_empty() { "/" } else { folder }
}
