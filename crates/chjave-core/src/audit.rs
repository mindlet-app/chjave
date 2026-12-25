//! The health of the entries themselves: reused, weak or old passwords,
//! accounts without a second factor, keys that no longer open anything.
//!
//! Everything is decrypted in memory, compared, then dropped. The result
//! names entries and reasons, never a value: an interface can show it, a
//! log can keep it, an assistant can read it.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::{BuildHasher, RandomState};

use crate::Result;
use crate::change::{Change, Kind};
use crate::generate::estimate_entropy;
use crate::git::Commit;
use crate::gpg::Key;
use crate::keys::KnownKeys;
use crate::space::full_name;
use crate::store::Store;

/// Two years: past that, a password is "old". Only a tip: changing a good
/// password for no reason brings nothing.
pub const OLD_AFTER: u64 = 2 * 365 * 24 * 60 * 60;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Audit {
    /// How many entries were read.
    pub checked: usize,
    /// Entries this Mac cannot decrypt.
    pub unreadable: Vec<String>,
    /// Groups of entries sharing one password, the largest first.
    pub reused: Vec<Vec<String>>,
    pub weak: Vec<Weak>,
    /// Accounts on a website with no two-factor code.
    pub without_otp: Vec<String>,
    /// Passwords unchanged for more than two years, the oldest first.
    pub old: Vec<Aged>,
    /// Every key the store is encrypted for, and the folders that use it.
    pub keys: Vec<KeyCheck>,
    /// Passwords to change since someone was taken off their folder, and
    /// not changed yet.
    pub to_change: Vec<ToChange>,
    /// Files whose entry is gone. They are not decrypted.
    pub orphans: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToChange {
    pub path: String,
    /// Who was taken off, as the commit says.
    pub person: String,
    /// Unix time of that commit.
    pub since: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Weak {
    pub path: String,
    pub weakness: Weakness,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weakness {
    /// One of the passwords tried first by anyone guessing.
    Common,
    /// Fewer than ten characters: the number.
    Short(u32),
    /// Long enough, but from too few kinds of characters, or repeated.
    Simple,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aged {
    pub path: String,
    /// Unix time of the last change of the password.
    pub since: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyCheck {
    /// As written in `.gpg-id`.
    pub recipient: String,
    /// What GnuPG knows of it. None when it does not know the key at all.
    pub key: Option<Key>,
    /// The folders encrypted for it; "" is the root of the store.
    pub folders: Vec<String>,
}

/// Reads every entry and says what deserves a look. `now` is Unix time.
pub fn audit(store: &Store, now: u64) -> Result<Audit> {
    let entries = store.entries()?;
    let mut audit = Audit::default();
    // Passwords are grouped by a keyed hash, not kept: the key is random
    // for each run.
    let hasher = RandomState::new();
    let mut by_password: HashMap<u64, Vec<String>> = HashMap::new();
    let mut dated: Vec<String> = Vec::new();

    // The entries of a folder are encrypted for the same people.
    let mut recipients: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut folders = HashSet::new();
    for folder in entries.iter().map(|entry| &entry.folder) {
        if !folders.insert(folder) {
            continue;
        }
        let (_, keys) = store.folder_recipients(folder).unwrap_or_default();
        for key in keys {
            recipients.entry(key).or_default().push(folder.clone());
        }
    }

    for entry in &entries {
        // Probably a contract or a key: nothing a password check can say.
        if store.is_orphan(&entry.path) {
            audit.orphans.push(entry.path.clone());
            continue;
        }
        let Ok(secret) = store.read(&entry.path) else {
            audit.unreadable.push(entry.path.clone());
            continue;
        };
        audit.checked += 1;
        let password = secret.password.trim();
        let is_dev = secret.env().is_some();
        if !password.is_empty() {
            by_password
                .entry(hasher.hash_one(password))
                .or_default()
                .push(entry.path.clone());
            if let Some(weakness) = weakness(password) {
                audit.weak.push(Weak {
                    path: entry.path.clone(),
                    weakness,
                });
            }
            // A secret for developers says when it expires: its age is
            // not a question.
            if !(is_dev && secret.expires().is_some()) {
                dated.push(entry.path.clone());
            }
        }
        let is_website = secret
            .url
            .as_deref()
            .is_some_and(|url| !url.trim().is_empty());
        if is_website && !is_dev && !secret.has_otp() {
            audit.without_otp.push(entry.path.clone());
        }
    }

    audit.reused = by_password
        .into_values()
        .filter(|paths| paths.len() > 1)
        .collect();
    audit
        .reused
        .sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));

    // One time line for every repository, with the names the store uses: an
    // entry may have been written in the store, then in a shared folder.
    let mut touched = Vec::new();
    let mut unshared = Vec::new();
    for space in store.spaces().unwrap_or_default() {
        let named = |paths: Vec<String>| -> Vec<String> {
            paths
                .iter()
                .map(|path| full_name(&space.folder, path))
                .collect()
        };
        let of_space = |events: Vec<(Commit, Vec<String>)>| {
            events
                .into_iter()
                .map(|(commit, paths)| (commit, named(paths)))
                .collect::<Vec<_>>()
        };
        touched.extend(of_space(space.repository.touched().unwrap_or_default()));
        unshared.extend(of_space(space.repository.unshared().unwrap_or_default()));
    }
    // Newest first: a path named twice keeps the latest removal.
    touched.sort_by_key(|(commit, _)| std::cmp::Reverse(commit.date));
    unshared.sort_by_key(|(commit, _)| std::cmp::Reverse(commit.date));
    let changed = passwords_changed(&touched);
    for (commit, paths) in unshared {
        let person = Change::read(&commit.message).previous;
        for path in paths {
            let changed_since = changed
                .get(path.as_str())
                .is_some_and(|date| *date > commit.date);
            let known = audit.to_change.iter().any(|item| item.path == path);
            if !changed_since && !known && entries.iter().any(|entry| entry.path == path) {
                audit.to_change.push(ToChange {
                    path,
                    person: person.clone(),
                    since: commit.date,
                });
            }
        }
    }
    for path in dated {
        if let Some(since) = changed.get(path.as_str()).copied()
            && now.saturating_sub(since) > OLD_AFTER
        {
            audit.old.push(Aged { path, since });
        }
    }
    audit.to_change.sort_by(|a, b| a.path.cmp(&b.path));
    audit.old.sort_by_key(|aged| aged.since);

    let known = KnownKeys::of_gnupg();
    audit.keys = recipients
        .into_iter()
        .map(|(recipient, folders)| KeyCheck {
            key: known.find(&recipient),
            recipient,
            folders,
        })
        .collect();
    Ok(audit)
}

/// When the password of each entry last changed, from the commit messages,
/// the newest first in `touched`. An entry is left out when the history does
/// not say: it was written by `pass`, or renamed since.
fn passwords_changed(touched: &[(Commit, Vec<String>)]) -> HashMap<&str, u64> {
    let mut dates = HashMap::new();
    for (commit, files) in touched {
        let change = Change::read(&commit.message);
        let is_password = match change.kind {
            Kind::Added | Kind::Settled | Kind::Imported => true,
            Kind::Edited | Kind::Restored => change.fields.iter().any(|field| field == "password"),
            Kind::Renamed
            | Kind::Removed
            | Kind::Shared
            | Kind::Unshared
            | Kind::Opened
            | Kind::Joined
            | Kind::Left
            | Kind::FileAdded
            | Kind::FileReplaced
            | Kind::FileRemoved
            | Kind::FileRenamed
            | Kind::Other => false,
        };
        if is_password {
            for path in files.iter().filter_map(|file| file.strip_suffix(".gpg")) {
                dates.entry(path).or_insert(commit.date);
            }
        }
    }
    dates
}

/// Why a password is weak, if it is. A short code made only of digits is
/// a PIN, not a password: it is left alone.
pub fn weakness(password: &str) -> Option<Weakness> {
    let length = password.chars().count();
    if length <= 8 && password.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let lower = password.to_lowercase();
    let stem = lower.trim_end_matches(|c: char| c.is_ascii_digit() || "!?.*#@$".contains(c));
    if COMMON.contains(&lower.as_str()) || (stem.len() >= 4 && COMMON.contains(&stem)) {
        return Some(Weakness::Common);
    }
    if length < 10 {
        return Some(Weakness::Short(length as u32));
    }
    let mut distinct: Vec<char> = password.chars().collect();
    distinct.sort_unstable();
    distinct.dedup();
    // One kind of character only (all lower case, all digits): fine for
    // a long passphrase, guessable below sixteen.
    let families = [
        password.chars().any(|c| c.is_ascii_lowercase()),
        password.chars().any(|c| c.is_ascii_uppercase()),
        password.chars().any(|c| c.is_ascii_digit()),
        password.chars().any(|c| !c.is_ascii_alphanumeric()),
    ];
    let one_kind = families.iter().filter(|&&used| used).count() == 1;
    if estimate_entropy(password) < 50.0 || distinct.len() * 3 < length || (one_kind && length < 16)
    {
        return Some(Weakness::Simple);
    }
    None
}

/// The passwords tried first, in English and in French, lower case.
const COMMON: &[&str] = &[
    "123456",
    "password",
    "12345678",
    "qwerty",
    "123456789",
    "12345",
    "1234",
    "111111",
    "1234567",
    "dragon",
    "123123",
    "baseball",
    "abc123",
    "football",
    "monkey",
    "letmein",
    "shadow",
    "master",
    "666666",
    "qwertyuiop",
    "123321",
    "mustang",
    "1234567890",
    "michael",
    "654321",
    "superman",
    "1qaz2wsx",
    "7777777",
    "121212",
    "000000",
    "qazwsx",
    "123qwe",
    "killer",
    "trustno1",
    "jordan",
    "jennifer",
    "zxcvbnm",
    "asdfgh",
    "hunter",
    "buster",
    "soccer",
    "harley",
    "batman",
    "andrew",
    "tigger",
    "sunshine",
    "iloveyou",
    "charlie",
    "robert",
    "thomas",
    "hockey",
    "ranger",
    "daniel",
    "starwars",
    "klaster",
    "112233",
    "george",
    "computer",
    "michelle",
    "jessica",
    "pepper",
    "admin",
    "welcome",
    "login",
    "passw0rd",
    "password1",
    "azerty",
    "azertyuiop",
    "motdepasse",
    "soleil",
    "bonjour",
    "doudou",
    "loulou",
    "chouchou",
    "marseille",
    "chocolat",
    "nicolas",
    "camille",
    "julien",
    "coucou",
    "jetaime",
    "princesse",
    "football",
    "liverpool",
    "arsenal",
    "changeme",
    "secret",
    "qwerty123",
    "azerty123",
    "admin123",
    "root",
    "toor",
    "test",
    "guest",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_why_a_password_is_weak() {
        assert_eq!(weakness("azerty"), Some(Weakness::Common));
        assert_eq!(weakness("Soleil2024!"), Some(Weakness::Common));
        assert_eq!(weakness("x7Gq-p2"), Some(Weakness::Short(7)));
        assert_eq!(weakness("aaaaaaaaaaaaaaaa"), Some(Weakness::Simple));
        assert_eq!(weakness("lowercaseonly"), Some(Weakness::Simple));
        assert_eq!(weakness("Kq7-pont-ruisseau-92"), None);
        // A PIN is not a password.
        assert_eq!(weakness("4821"), None);
    }

    #[test]
    fn dates_a_password_by_its_last_change() {
        let commit = |date, message: &str| Commit {
            id: String::new(),
            author: String::new(),
            date,
            message: message.to_string(),
        };
        let file = vec!["a/b.gpg".to_string()];
        let touched = vec![
            (commit(30, "Edit a/b: notes"), file.clone()),
            (commit(20, "Edit a/b: password, url"), file.clone()),
            (commit(10, "Add a/b"), file.clone()),
        ];
        assert_eq!(passwords_changed(&touched), HashMap::from([("a/b", 20)]));
    }
}
