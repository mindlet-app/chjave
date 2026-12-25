//! Sharing a folder: who can decrypt it, and changing that.
//!
//! With `pass`, a folder is shared by listing several keys in its
//! `.gpg-id`: every entry is encrypted for each of them. Adding someone
//! means encrypting every entry again, for one more key. Taking someone
//! off protects what is written next, not what they already read: their
//! copy of the repository still opens with their key. The commit that
//! takes them off names the passwords to change, and the health check
//! follows them until they are.

use std::fs;
use std::path::Path;

use crate::Result;
use crate::error::Error;
use crate::files::{Before, write_atomically};
use crate::gpg::Key;
use crate::keys::Keys;
use crate::store::Store;

/// Someone a folder is encrypted for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    /// As written in `.gpg-id`: a fingerprint, an id, an address.
    pub recipient: String,
    /// What is known here of the key. None when it is not here.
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
pub fn sharing(store: &Store, keys: &dyn Keys, folder: &str) -> Result<Sharing> {
    let (decided_by, recipients) = store.folder_recipients(folder)?;
    let people = recipients
        .into_iter()
        .map(|recipient| {
            let key = keys.public_key(&recipient);
            let fingerprint = key
                .as_ref()
                .map_or(recipient.clone(), |key| key.fingerprint.clone());
            Person {
                certified: key.as_ref().and_then(|_| keys.certified(&fingerprint)),
                is_mine: keys.has_secret_key(&fingerprint),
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
/// the people of `folder`: the key is kept here, with a note that you checked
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
    keys: &dyn Keys,
    folder: &str,
    data: &[u8],
    fingerprint: &str,
) -> Result<usize> {
    let offered = keys.read_keys(data)?;
    let key = offered
        .into_iter()
        .find(|key| key.fingerprint.eq_ignore_ascii_case(fingerprint))
        .ok_or(Error::NoKeyFound)?;
    keys.trust(data, &key.fingerprint)?;
    let (_, mut recipients) = store.folder_recipients(folder)?;
    let known = recipients.iter().any(|recipient| {
        keys.public_key(recipient)
            .is_some_and(|known| known.fingerprint == key.fingerprint)
    });
    if known {
        return Ok(0);
    }
    recipients.push(key.fingerprint.clone());
    // In a folder with its own repository, the key goes with it: the others
    // need it to write, and find it there.
    let mut also = Vec::new();
    if let Some(space) = space_deciding(store, folder)? {
        let file = store.space_key_file(&space, &key.fingerprint)?;
        if !file.exists() {
            also.push(Before::of(&file)?);
            write_key(&file, &keys.public_key_text(&key.fingerprint)?)?;
        }
    }
    store.reencrypt(folder, &recipients, &also, |space| {
        let folder = folder_word(space.inside(folder.trim_matches('/')));
        format!("Share {folder} with {}", key.name())
    })
}

/// Takes `recipient` (as written in `.gpg-id`) off `folder`, then encrypts
/// every entry again for the others. The commit lists `to_change`, the
/// passwords the person could read and that should change on their sites.
/// Refuses to take off the last key whose private half is here.
pub fn remove(
    store: &Store,
    keys: &dyn Keys,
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
    if !remaining.iter().any(|kept| keys.has_secret_key(kept)) {
        return Err(Error::LastOwnKey);
    }
    let name = keys
        .public_key(recipient)
        .map(|key| key.name().to_string())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| recipient.to_string());
    let mut also = Vec::new();
    if let (Some(space), Some(key)) = (space_deciding(store, folder)?, keys.public_key(recipient)) {
        let file = store.space_key_file(&space, &key.fingerprint)?;
        let before = Before::of(&file)?;
        if fs::remove_file(&file).is_ok() {
            also.push(before);
        }
    }
    store.reencrypt(folder, &remaining, &also, |space| {
        let folder = folder_word(space.inside(folder.trim_matches('/')));
        let mut message = format!("Unshare {folder} from {name}");
        if !to_change.is_empty() {
            message.push('\n');
        }
        for path in to_change {
            message.push_str(&format!("\nChange {}", space.inside(path)));
        }
        message
    })
}

/// The folder with its own repository that `folder` is, if it is one. A
/// folder inside it may have other readers: its keys are not everyone's.
fn space_deciding(store: &Store, folder: &str) -> Result<Option<String>> {
    let folder = folder.trim_matches('/');
    let space = store.space_of(folder)?;
    Ok((!space.is_store() && space.folder == folder).then_some(space.folder))
}

fn write_key(file: &Path, key: &[u8]) -> Result<()> {
    if let Some(parent) = file.parent() {
        fs::create_dir_all(parent)?;
    }
    write_atomically(file, key)
}

/// A key found in a shared folder that its list does not name: someone who
/// joined it and asks to read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub key: Key,
    /// The exported key, to give to [`add`] once its fingerprint is read
    /// aloud by its owner.
    pub data: Vec<u8>,
}

/// Who asks to read the shared folder `folder`.
pub fn requests(store: &Store, keys: &dyn Keys, folder: &str) -> Result<Vec<Request>> {
    let (_, recipients) = store.folder_recipients(folder)?;
    let known: Vec<String> = recipients
        .iter()
        .map(|recipient| {
            keys.public_key(recipient)
                .map_or_else(|| recipient.clone(), |key| key.fingerprint)
        })
        .collect();
    Ok(carried(store, keys, folder)?
        .into_iter()
        .filter(|request| !known.iter().any(|known| names(known, &request.key)))
        .collect())
}

/// The keys a shared folder carries for people already in its list, but
/// that are not known here yet: what is missing to write in it. Each
/// is to be checked with its owner, then given to [`add`].
pub fn to_check(store: &Store, keys: &dyn Keys, folder: &str) -> Result<Vec<Request>> {
    let (_, recipients) = store.folder_recipients(folder)?;
    Ok(carried(store, keys, folder)?
        .into_iter()
        .filter(|request| {
            recipients
                .iter()
                .any(|recipient| names(recipient, &request.key))
                && keys.public_key(&request.key.fingerprint).is_none()
        })
        .collect())
}

/// Gives `folder` its own repository, with the public keys of the people
/// who already read it: the next ones find there what they need to write.
pub fn open_space(store: &Store, keys: &dyn Keys, folder: &str) -> Result<()> {
    let (_, recipients) = store.folder_recipients(folder)?;
    let mut carried = Vec::new();
    // A key that is not here is one its owner will leave.
    for key in recipients
        .iter()
        .filter_map(|recipient| keys.public_key(recipient))
    {
        let text = keys.public_key_text(&key.fingerprint)?;
        carried.push((key.fingerprint, text));
    }
    store.create_space(folder, &carried)
}

/// Brings the shared folder at `url`, under the name `folder`, and leaves
/// your key in it: you see its names at once, and its secrets when one of
/// its people adds you. Send it with a sync.
pub fn join_space(store: &Store, keys: &dyn Keys, url: &str, folder: &str) -> Result<()> {
    let own = own_key(store, keys)?;
    store.join_space(url, folder)?;
    leave_key(store, keys, folder, &own)?;
    Ok(())
}

/// The key of yours that opens the store.
pub fn own_key(store: &Store, keys: &dyn Keys) -> Result<String> {
    let (_, recipients) = store.folder_recipients("")?;
    let mine = recipients
        .iter()
        .filter(|recipient| keys.has_secret_key(recipient))
        .find_map(|recipient| keys.public_key(recipient));
    mine.map(|key| key.fingerprint)
        .ok_or_else(|| Error::KeyMissing {
            key: recipients.first().cloned().unwrap_or_default(),
        })
}

/// Leaves your public key in a shared folder: how you ask to read it, or,
/// if you already do, how the others get what they need to write for you.
/// Returns false when it was already there. Send it with a sync.
pub fn leave_key(store: &Store, keys: &dyn Keys, folder: &str, fingerprint: &str) -> Result<bool> {
    let key = keys
        .public_key(fingerprint)
        .ok_or_else(|| Error::KeyMissing {
            key: fingerprint.to_string(),
        })?;
    if store.space_key_file(folder, &key.fingerprint)?.exists() {
        return Ok(false);
    }
    let text = keys.public_key_text(&key.fingerprint)?;
    let message = format!("Leave the public key of {}", key.name());
    store.put_space_key(folder, &key.fingerprint, &text, &message)?;
    Ok(true)
}

fn carried(store: &Store, keys: &dyn Keys, folder: &str) -> Result<Vec<Request>> {
    Ok(store
        .space_keys(folder)?
        .into_iter()
        .filter_map(|data| {
            // One key per file: what cannot be read is nobody's request.
            let [key] = <[Key; 1]>::try_from(keys.read_keys(&data).ok()?).ok()?;
            Some(Request { key, data })
        })
        .collect())
}

/// Whether `recipient`, as written in `.gpg-id`, is this key: a fingerprint
/// or the end of one, or its address.
fn names(recipient: &str, key: &Key) -> bool {
    let id = recipient.trim_start_matches("0x").to_uppercase();
    let is_id = id.len() >= 16 && id.chars().all(|c| c.is_ascii_hexdigit());
    (is_id && key.fingerprint.to_uppercase().ends_with(&id))
        || (!key.email().is_empty() && key.email().eq_ignore_ascii_case(recipient))
}

/// How a folder is written in a commit message: "/" for the root.
fn folder_word(folder: &str) -> &str {
    let folder = folder.trim_matches('/');
    if folder.is_empty() { "/" } else { folder }
}
