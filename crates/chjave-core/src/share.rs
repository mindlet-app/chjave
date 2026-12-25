//! Sharing a folder: who can decrypt it, and changing that.
//!
//! With `pass`, a folder is shared by listing several keys in its
//! `.gpg-id`: every entry is encrypted for each of them. Adding someone
//! means encrypting every entry again, for one more key. Taking someone
//! off protects what is written next, not what they already read: their
//! copy of the repository still opens with their key. The commit that
//! takes them off names the passwords to change, and the health check
//! follows them until they are.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use crate::Result;
use crate::change::{TO_CHANGE, UNSHARE};
use crate::error::Error;
use crate::files::{Before, write_atomically};
use crate::gpg::{Key, Strictness, short_id};
use crate::keys::{Keys, KnownKeys};
use crate::store::Store;

/// Someone an entry, or a folder, is encrypted for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    /// As written in `.gpg-id`: a fingerprint, an id, an address.
    pub recipient: String,
    /// What is known here of the key. None when it is not here.
    pub key: Option<Key>,
    /// The private half is here.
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

    /// The end of the fingerprint, to tell keys apart: see [`Key::short_id`].
    pub fn short_id(&self) -> String {
        self.key
            .as_ref()
            .map_or_else(|| short_id(&self.recipient), Key::short_id)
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
    /// The day the fingerprint of a key was checked with its owner, by
    /// fingerprint.
    checked: HashMap<String, u64>,
}

impl Sharing {
    /// When one of your keys certified the key of `person`, Unix time: the
    /// day its fingerprint was checked with its owner, on this Mac.
    pub fn checked(&self, person: &Person) -> Option<u64> {
        let key = person.key.as_ref()?;
        self.checked.get(&key.fingerprint).copied()
    }
}

/// Who can decrypt the entry `path`, or could if it was written now.
pub fn readers(store: &Store, known: &KnownKeys, path: &str) -> Result<Vec<Person>> {
    Ok(people(known, store.recipients(path)?))
}

/// The people the lines of a `.gpg-id` mean.
fn people(known: &KnownKeys, recipients: Vec<String>) -> Vec<Person> {
    let person = |recipient: String| {
        let key = known.find(&recipient);
        Person {
            recipient,
            is_mine: key.as_ref().is_some_and(|key| known.is_mine(key)),
            key,
        }
    };
    recipients.into_iter().map(person).collect()
}

/// Who can decrypt `folder` ("" for the root).
pub fn sharing(store: &Store, known: &KnownKeys, folder: &str) -> Result<Sharing> {
    let (decided_by, recipients) = store.folder_recipients(folder)?;
    let people = people(known, recipients);
    let fingerprints: Vec<&str> = people
        .iter()
        .filter_map(|person| Some(person.key.as_ref()?.fingerprint.as_str()))
        .collect();
    Ok(Sharing {
        folder: folder.to_string(),
        decided_by,
        checked: known.certified(&fingerprints),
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
        let mut message = format!("{UNSHARE}{folder} from {name}");
        if !to_change.is_empty() {
            message.push('\n');
        }
        for path in to_change {
            message.push_str(&format!("\n{TO_CHANGE}{}", space.inside(path)));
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

/// A key a shared folder carries, to check with its owner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub key: Key,
    /// The exported key, to give to [`add`] once its fingerprint is read
    /// aloud by its owner.
    pub data: Vec<u8>,
}

/// Who is at the door of a shared folder: the keys it carries, and what
/// each waits for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Door {
    /// People who joined and ask to read: the list does not name them.
    pub requests: Vec<Request>,
    /// People who already read, whose key is not known here: nothing can be
    /// written for them before it is checked.
    pub to_check: Vec<Request>,
    /// Your own key, when you are the one who waits.
    pub yours_waiting: Option<Key>,
}

/// Who is at the door of the shared folder `folder`.
pub fn door(store: &Store, known: &KnownKeys, folder: &str) -> Result<Door> {
    let (_, lines) = store.folder_recipients(folder)?;
    let mut readers: Vec<String> = Vec::new();
    let mut others: Vec<String> = Vec::new();
    for line in lines {
        match known.listed(&line) {
            Some(key) => readers.push(key.fingerprint.clone()),
            None => others.push(line),
        }
    }
    let carried: Vec<Request> = store
        .space_keys(folder)?
        .into_iter()
        // The key of a reader that is known here waits for nothing.
        .filter(|(fingerprint, _)| !readers.contains(fingerprint))
        .filter_map(|(_, data)| {
            // What cannot be read is nobody's request.
            let key = known.read_one(&data)?;
            Some(Request { key, data })
        })
        .collect();
    for line in others {
        let mut named = carried
            .iter()
            .filter(|request| request.key.is_named_by(&line, Strictness::Strict))
            .peekable();
        if named.peek().is_none() {
            readers.extend(known.ask(&line).map(|key| key.fingerprint));
        }
        readers.extend(named.map(|request| request.key.fingerprint.clone()));
    }

    let mut door = Door::default();
    for request in carried {
        if !readers.contains(&request.key.fingerprint) {
            if known.is_mine(&request.key) {
                door.yours_waiting.get_or_insert(request.key);
            } else {
                door.requests.push(request);
            }
        } else if !known.is_known(&request.key) {
            door.to_check.push(request);
        }
    }
    Ok(door)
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

/// How a folder is written in a commit message: "/" for the root.
fn folder_word(folder: &str) -> &str {
    let folder = folder.trim_matches('/');
    if folder.is_empty() { "/" } else { folder }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::crypto::rehearsal::stopping_after;

    /// Keys written as they are: "ADA…" for a fingerprint. Notes what it is
    /// asked, since each question costs a process with GnuPG.
    #[derive(Default)]
    struct Fake {
        public: Vec<Key>,
        own: Vec<Key>,
        questions: Mutex<Vec<String>>,
    }

    impl Fake {
        fn asked(&self, question: impl Into<String>) {
            self.questions.lock().unwrap().push(question.into());
        }
    }

    impl Keys for Fake {
        fn public_keys(&self) -> Result<Vec<Key>> {
            self.asked("public keys");
            Ok(self.public.clone())
        }

        fn secret_keys(&self) -> Result<Vec<Key>> {
            self.asked("own keys");
            Ok(self.own.clone())
        }

        fn public_key(&self, key: &str) -> Option<Key> {
            self.asked(format!("who is {key}"));
            // The id of a subkey: only GnuPG knows whose it is.
            (key == "5UBKEY").then(|| self.public[1].clone())
        }

        fn has_secret_key(&self, _key: &str) -> bool {
            unreachable!()
        }

        fn public_key_text(&self, _fingerprint: &str) -> Result<Vec<u8>> {
            unreachable!()
        }

        fn read_keys(&self, data: &[u8]) -> Result<Vec<Key>> {
            let name = String::from_utf8_lossy(data).into_owned();
            self.asked(format!("read {name}"));
            match name.as_str() {
                "broken" => Err(Error::NoKeyFound),
                name => Ok(vec![key(name)]),
            }
        }

        fn trust(&self, _data: &[u8], _fingerprint: &str) -> Result<()> {
            unreachable!()
        }

        fn certified(&self, fingerprints: &[&str]) -> HashMap<String, u64> {
            self.asked("certified");
            fingerprints
                .iter()
                .map(|key| (key.to_string(), 7))
                .collect()
        }
    }

    /// "ada" has the fingerprint "ADA0000…" in hexadecimal digits only.
    fn key(name: &str) -> Key {
        Key {
            fingerprint: fingerprint(name),
            user_id: format!("{name} <{name}@example.com>"),
            created: None,
            expires: None,
            algorithm: String::new(),
        }
    }

    fn fingerprint(name: &str) -> String {
        let id: String = name.bytes().map(|byte| format!("{byte:02X}")).collect();
        format!("{id:0<40}")
    }

    fn store_with(lines: &[String], carried: &[&str]) -> (tempfile::TempDir, Store) {
        let folder = tempfile::tempdir().unwrap();
        let store =
            Store::create_with(folder.path(), lines, false, stopping_after(9, || ())).unwrap();
        fs::create_dir(folder.path().join("acme")).unwrap();
        for name in carried {
            let file = store.space_key_file("acme", &fingerprint(name)).unwrap();
            write_key(&file, name.as_bytes()).unwrap();
        }
        (folder, store)
    }

    #[test]
    fn who_is_at_the_door_is_found_with_few_questions() {
        let keys = Arc::new(Fake {
            public: vec![key("ada"), key("indigo")],
            own: vec![key("ada"), key("vela")],
            ..Fake::default()
        });
        let lines = [
            fingerprint("ada"),
            "5UBKEY".to_string(),
            "nour@example.com".to_string(),
        ];
        let carried = ["ada", "indigo", "nour", "camille", "vela", "broken"];
        let (_folder, store) = store_with(&lines, &carried);
        let shared: Arc<dyn Keys> = keys.clone();
        let door = door(&store, &shared.into(), "acme").unwrap();

        let names = |requests: &[Request]| -> Vec<String> {
            requests
                .iter()
                .map(|request| request.key.name().to_string())
                .collect()
        };
        assert_eq!(names(&door.requests), ["camille"]);
        assert_eq!(names(&door.to_check), ["nour"]);
        assert_eq!(door.yours_waiting, Some(key("vela")));

        let mut questions = keys.questions.lock().unwrap().clone();
        questions.sort();
        assert_eq!(
            questions,
            [
                "own keys",
                "public keys",
                "read broken",
                "read camille",
                "read indigo",
                "read nour",
                "read vela",
                "who is 5UBKEY",
            ]
        );
    }

    #[test]
    fn a_door_where_nobody_waits_costs_one_question() {
        let keys = Arc::new(Fake {
            public: vec![key("ada"), key("indigo")],
            own: vec![key("ada")],
            ..Fake::default()
        });
        let lines = [fingerprint("ada"), fingerprint("indigo")];
        let (_folder, store) = store_with(&lines, &["ada", "indigo"]);
        let shared: Arc<dyn Keys> = keys.clone();
        let known = KnownKeys::from(shared);
        for _ in 0..2 {
            assert_eq!(door(&store, &known, "acme").unwrap(), Door::default());
        }
        assert_eq!(*keys.questions.lock().unwrap(), ["public keys"]);

        let sharing = sharing(&store, &known, "acme").unwrap();
        let people = &sharing.people;
        assert_eq!((people[0].is_mine, people[1].is_mine), (true, false));
        assert_eq!(sharing.checked(&people[1]), Some(7));
        assert_eq!(keys.questions.lock().unwrap().len(), 3);
    }

    #[test]
    fn readers_are_listed_with_nobody_to_ask() {
        let (_folder, store) = store_with(&[fingerprint("ada")], &["nour"]);
        let known = KnownKeys::default();
        let people = sharing(&store, &known, "").unwrap().people;
        assert_eq!(people[0].name(), fingerprint("ada"));
        assert_eq!(people[0].short_id(), "0000 0000 0000 0000");
        assert_eq!(door(&store, &known, "acme").unwrap(), Door::default());
    }
}
