//! Remembering which entries are used, to show them first.
//!
//! This is a small JSON file kept outside the store. It holds entry names,
//! counts and dates, never a secret. It also notes what is only known once
//! an entry was decrypted, and says nothing about its value: whether it has
//! a two-factor code, its website, and for a secret for developers the name
//! of its variable and its expiry. That is what lists, reminders and the
//! browser are given without decrypting the whole store.
//!
//! The favorites are here too: they are the choice of one person, on this
//! Mac, and the store may be shared.

use std::collections::BTreeMap;
use std::env;
use std::fs::{self, File};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::change::Kind;
use crate::dev::{Day, Expiry};
use crate::error::Result;
use crate::files::write_atomically;
use crate::overview;
use crate::secret::Secret;
use crate::space::Event;
use crate::store::Entry;

/// After this many days without use, an entry counts half as much.
const HALF_LIFE_DAYS: f64 = 30.0;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    /// How many times the entry was copied or opened.
    #[serde(default)]
    pub count: u32,
    /// Unix time of the last use.
    #[serde(default)]
    pub last_used: u64,
    /// Whether the entry has a two-factor code. Unknown until decrypted once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub has_otp: Option<bool>,
    /// The variable of a secret for developers: `STRIPE_SECRET_KEY`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub env: Option<String>,
    /// Its expiry, as written in the entry: `2027-03-01`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires: Option<String>,
    /// The website it opens, `https://github.com`, and nothing after it: the
    /// rest of an address can hold a token. Empty when the entry has none,
    /// unknown until decrypted once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub site: Option<String>,
    /// Pinned by the person: shown before the others.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub favorite: bool,
}

/// A secret to renew: it expired, or will within 30 days.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Due {
    pub path: String,
    pub env: Option<String>,
    /// As written in the entry: `2027-03-01`.
    pub expires: String,
    pub expiry: Expiry,
}

/// What the usage file says, by path.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Usage {
    records: BTreeMap<String, Record>,
}

impl Usage {
    /// Reads the file. A missing or unreadable file is an empty history:
    /// without it, only the order of the list and the pins are missing.
    pub fn load(file: &Path) -> Self {
        fs::read(file)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    /// Reads the file, changes what it says and writes it again. The app,
    /// the terminal and a browser may do it at once: each waits for the
    /// one before, or a change would be lost, and a favorite with it.
    ///
    /// A file that cannot be understood is set aside, under the name
    /// "usage.broken.json", rather than written over.
    pub fn update(file: &Path, change: impl FnOnce(&mut Self)) -> Result<()> {
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder)?;
        }
        // Beside, and never replaced: a lock on the file itself would be on
        // the one that has just lost its name. Released when it is closed.
        let turn = File::create(file.with_extension("lock"))?;
        // A disk that knows no lock is no reason to remember nothing.
        let _ = turn.lock();
        let mut usage = match fs::read(file) {
            Ok(bytes) => match serde_json::from_slice(&bytes) {
                Ok(usage) => usage,
                Err(_) => {
                    fs::rename(file, file.with_extension("broken.json"))?;
                    Self::default()
                }
            },
            Err(error) if error.kind() == ErrorKind::NotFound => Self::default(),
            Err(error) => return Err(error.into()),
        };
        change(&mut usage);
        let json = serde_json::to_vec_pretty(&usage).map_err(io::Error::other)?;
        write_atomically(file, &json)
    }

    pub fn record(&self, path: &str) -> Option<&Record> {
        self.records.get(path)
    }

    /// Notes that `path` was just used.
    pub fn mark_used(&mut self, path: &str, now: u64) {
        let record = self.records.entry(path.to_string()).or_default();
        record.count += 1;
        record.last_used = now;
    }

    /// Notes whether `path` has a two-factor code.
    pub fn set_has_otp(&mut self, path: &str, has_otp: bool) {
        self.records.entry(path.to_string()).or_default().has_otp = Some(has_otp);
    }

    /// Notes what decrypting `path` taught: its two-factor code, its
    /// variable, its expiry, its website. Names and dates only, never a value.
    pub fn learn(&mut self, path: &str, secret: &Secret) {
        let record = self.records.entry(path.to_string()).or_default();
        record.has_otp = Some(secret.has_otp());
        record.env = secret.env().map(str::to_string);
        record.expires = secret.expires().map(str::to_string);
        let site = secret.url.as_deref().and_then(overview::site);
        record.site = Some(site.unwrap_or_default());
    }

    pub fn is_favorite(&self, path: &str) -> bool {
        self.records.get(path).is_some_and(|record| record.favorite)
    }

    /// Pins `path`, or takes the pin away.
    pub fn set_favorite(&mut self, path: &str, favorite: bool) {
        self.records.entry(path.to_string()).or_default().favorite = favorite;
    }

    /// Every entry known to be a secret for developers, by path.
    pub fn dev_secrets(&self) -> impl Iterator<Item = (&str, &Record)> {
        self.records
            .iter()
            .filter(|(_, record)| record.env.is_some() || record.expires.is_some())
            .map(|(path, record)| (path.as_str(), record))
    }

    /// The secrets to renew among `entries`, the soonest to expire first.
    /// Known without decrypting anything, so only for entries this machine
    /// has opened, with the date they had then.
    pub fn due(&self, entries: &[Entry], today: Day) -> Vec<Due> {
        let mut due: Vec<Due> = entries
            .iter()
            .filter_map(|entry| {
                let record = self.records.get(&entry.path)?;
                let expires = record.expires.clone()?;
                let expiry = Expiry::of(&expires, today).filter(|expiry| expiry.is_due())?;
                Some(Due {
                    path: entry.path.clone(),
                    env: record.env.clone(),
                    expires,
                    expiry,
                })
            })
            .collect();
        due.sort_by_key(|due| due.expiry.days_left());
        due
    }

    /// Carries what is known of `from` over to its new name `to`.
    pub fn rename(&mut self, from: &str, to: &str) {
        if let Some(record) = self.records.remove(from) {
            self.records.insert(to.to_string(), record);
        }
    }

    pub fn forget(&mut self, path: &str) {
        self.records.remove(path);
    }

    /// Follows what a sync brought, the newest first as Git lists it: an
    /// entry someone else renamed, alone or with its folder, keeps what is
    /// known of it, and one they removed is forgotten. `exists` says which
    /// entries the store holds now.
    pub fn follow(&mut self, received: &[Event], exists: impl Fn(&str) -> bool) {
        for event in received.iter().rev() {
            let change = event.change();
            let from = match change.kind {
                Kind::Renamed => &change.previous,
                Kind::Removed => &change.path,
                _ => continue,
            };
            let moved: Vec<(String, String)> = self
                .records
                .keys()
                // A message says "clients" for the entry or for the folder:
                // what is still in the store did not move.
                .filter(|path| !exists(path))
                .filter_map(|path| {
                    let rest = path.strip_prefix(from.as_str())?;
                    (rest.is_empty() || rest.starts_with('/'))
                        .then(|| (path.clone(), format!("{}{rest}", change.path)))
                })
                .collect();
            for (old, new) in moved {
                match change.kind {
                    Kind::Renamed => self.rename(&old, &new),
                    _ => self.forget(&old),
                }
            }
        }
    }

    /// Puts the favorites first, then the used entries, most relevant first
    /// in both, and leaves the others after them in the order given. A
    /// search keeps this order between entries that match as well.
    pub fn sort(&self, entries: &mut [Entry], now: u64) {
        // `sort_by` is stable: equal scores keep their order.
        entries.sort_by(|a, b| {
            let favorites = self.is_favorite(&b.path).cmp(&self.is_favorite(&a.path));
            favorites.then_with(|| {
                self.score(&b.path, now)
                    .total_cmp(&self.score(&a.path, now))
            })
        });
    }

    /// The `limit` entries used last, newest first.
    pub fn recent(&self, entries: &[Entry], limit: usize) -> Vec<Entry> {
        let mut used: Vec<&Entry> = entries
            .iter()
            .filter(|entry| self.last_used(&entry.path) > 0)
            .collect();
        used.sort_by_key(|entry| std::cmp::Reverse(self.last_used(&entry.path)));
        used.into_iter().take(limit).cloned().collect()
    }

    fn last_used(&self, path: &str) -> u64 {
        self.records.get(path).map_or(0, |record| record.last_used)
    }

    /// "Frecency": how often, weighed by how recently.
    fn score(&self, path: &str, now: u64) -> f64 {
        let Some(record) = self.records.get(path) else {
            return 0.0;
        };
        let age_days = now.saturating_sub(record.last_used) as f64 / 86_400.0;
        f64::from(record.count) * 0.5_f64.powf(age_days / HALF_LIFE_DAYS)
    }
}

/// Where Chjave keeps its own files: `$CHJAVE_DATA_DIR`, else the place the
/// system reserves for that.
pub fn default_data_dir() -> PathBuf {
    if let Some(folder) = env::var_os("CHJAVE_DATA_DIR") {
        return folder.into();
    }
    let home = env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    if cfg!(target_os = "macos") {
        home.join("Library/Application Support/Chjave")
    } else if let Some(data) = env::var_os("XDG_DATA_HOME") {
        Path::new(&data).join("chjave")
    } else {
        home.join(".local/share/chjave")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::Commit;

    const DAY: u64 = 86_400;

    fn entries(paths: &[&str]) -> Vec<Entry> {
        paths
            .iter()
            .map(|path| Entry::from_path(path.to_string()))
            .collect()
    }

    fn paths(entries: &[Entry]) -> Vec<&str> {
        entries.iter().map(|entry| entry.path.as_str()).collect()
    }

    #[test]
    fn used_entries_come_first() {
        let mut usage = Usage::default();
        usage.mark_used("c", 100 * DAY);
        let mut list = entries(&["a", "b", "c"]);
        usage.sort(&mut list, 100 * DAY);
        assert_eq!(paths(&list), ["c", "a", "b"]);
    }

    #[test]
    fn recent_use_beats_old_habit() {
        let mut usage = Usage::default();
        for _ in 0..3 {
            usage.mark_used("old", 0);
        }
        usage.mark_used("new", 100 * DAY);
        let mut list = entries(&["old", "new"]);
        usage.sort(&mut list, 100 * DAY);
        assert_eq!(paths(&list), ["new", "old"]);
    }

    #[test]
    fn lists_the_last_ones_used() {
        let mut usage = Usage::default();
        usage.mark_used("a", 10);
        usage.mark_used("b", 30);
        usage.mark_used("c", 20);
        let recent = usage.recent(&entries(&["a", "b", "c", "d"]), 2);
        assert_eq!(paths(&recent), ["b", "c"]);
    }

    #[test]
    fn survives_a_round_trip_on_disk() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("deep/usage.json");
        Usage::update(&file, |usage| {
            usage.mark_used("mindlet/github", 42);
            usage.set_has_otp("mindlet/github", true);
        })
        .unwrap();

        let loaded = Usage::load(&file);
        let record = loaded.record("mindlet/github").unwrap();
        assert_eq!(
            (record.count, record.last_used, record.has_otp),
            (1, 42, Some(true))
        );
    }

    #[test]
    fn changes_made_at_once_are_all_kept() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("usage.json");
        std::thread::scope(|scope| {
            for writer in 0..4 {
                let file = &file;
                scope.spawn(move || {
                    for number in 0..10 {
                        let path = format!("clients/{writer}-{number}");
                        Usage::update(file, |usage| usage.set_favorite(&path, true)).unwrap();
                    }
                });
            }
        });
        assert_eq!(Usage::load(&file).records.len(), 40);
    }

    #[test]
    fn learns_the_variable_and_the_expiry_but_never_the_value() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("usage.json");
        let secret = Secret::parse("sk_test_123\nenv: STRIPE_SECRET_KEY\nexpires: 2027-03-01");
        Usage::update(&file, |usage| {
            usage.learn("mindlet/dev/stripe-test", &secret);
            usage.learn("perso/github.com", &Secret::parse("hunter2"));
        })
        .unwrap();

        let saved = fs::read_to_string(&file).unwrap();
        assert!(saved.contains("STRIPE_SECRET_KEY") && !saved.contains("sk_test_123"));
        let mut usage = Usage::load(&file);
        let dev: Vec<&str> = usage.dev_secrets().map(|(path, _)| path).collect();
        assert_eq!(dev, ["mindlet/dev/stripe-test"]);

        // A line removed from the entry is forgotten here too.
        usage.learn("mindlet/dev/stripe-test", &Secret::parse("sk_test_123"));
        assert_eq!(usage.dev_secrets().count(), 0);
    }

    #[test]
    fn lists_what_to_renew_the_soonest_first() {
        let mut usage = Usage::default();
        for (path, expires) in [
            ("aurore/dev/later", "2027-03-01"),
            ("aurore/dev/soon", "2026-12-20"),
            ("aurore/dev/past", "2026-12-01"),
            ("aurore/dev/unclear", "next year"),
            ("aurore/dev/deleted", "2026-12-06"),
        ] {
            let text = format!("sk_test_123\nenv: KEY\nexpires: {expires}");
            usage.learn(path, &Secret::parse(&text));
        }
        usage.learn("aurore/account", &Secret::parse("hunter2"));
        let there = entries(&[
            "aurore/account",
            "aurore/dev/later",
            "aurore/dev/past",
            "aurore/dev/soon",
            "aurore/dev/unclear",
            "aurore/never-opened",
        ]);
        let due = usage.due(&there, Day::parse("2026-12-05").unwrap());
        let found: Vec<(&str, i64)> = due
            .iter()
            .map(|due| (due.path.as_str(), due.expiry.days_left()))
            .collect();
        assert_eq!(found, [("aurore/dev/past", -4), ("aurore/dev/soon", 15)]);
        assert_eq!(due[0].env.as_deref(), Some("KEY"));
    }

    #[test]
    fn learns_the_website_of_an_address_and_nothing_more() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("usage.json");
        let secret = Secret::parse("hunter2\nurl: https://GitHub.com/reset?token=t0k3n");
        Usage::update(&file, |usage| usage.learn("perso/github", &secret)).unwrap();

        let saved = fs::read_to_string(&file).unwrap();
        assert!(!saved.contains("t0k3n"), "{saved}");
        let mut usage = Usage::load(&file);
        let site = |usage: &Usage| usage.record("perso/github").unwrap().site.clone();
        assert_eq!(site(&usage).as_deref(), Some("https://github.com"));

        // An address removed from the entry is forgotten here too.
        usage.learn("perso/github", &Secret::parse("hunter2"));
        assert_eq!(site(&usage).as_deref(), Some(""));
    }

    #[test]
    fn favorites_come_before_the_most_used() {
        let mut usage = Usage::default();
        for _ in 0..5 {
            usage.mark_used("often", 100 * DAY);
        }
        usage.mark_used("pinned-used", 100 * DAY);
        usage.set_favorite("pinned", true);
        usage.set_favorite("pinned-used", true);
        let mut list = entries(&["never", "often", "pinned", "pinned-used"]);
        usage.sort(&mut list, 100 * DAY);
        assert_eq!(paths(&list), ["pinned-used", "pinned", "often", "never"]);

        usage.set_favorite("pinned", false);
        usage.sort(&mut list, 100 * DAY);
        assert_eq!(paths(&list), ["pinned-used", "often", "pinned", "never"]);
    }

    #[test]
    fn a_favorite_wins_a_tie_and_nothing_more() {
        let mut usage = Usage::default();
        usage.set_favorite("clients/vela/lettermint", true);
        usage.set_favorite("clients/legit-conseil", true);
        let mut list = entries(&[
            "clients/indigo/lettermint",
            "clients/legit-conseil",
            "clients/vela/lettermint",
            "perso/github",
        ]);
        usage.sort(&mut list, 0);
        let found = |query| {
            let hits = crate::search::search(&list, query);
            hits.into_iter()
                .map(|hit| hit.entry.path)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            found("letter"),
            ["clients/vela/lettermint", "clients/indigo/lettermint"]
        );
        // "git" starts "github" and is lost inside "legit".
        assert_eq!(found("git"), ["perso/github", "clients/legit-conseil"]);
    }

    #[test]
    fn a_favorite_follows_its_entry_and_goes_with_it() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("usage.json");
        Usage::update(&file, |usage| {
            usage.set_favorite("perso/forum", true);
            usage.rename("perso/forum", "archive/forum");
        })
        .unwrap();
        let mut usage = Usage::load(&file);
        assert!(usage.is_favorite("archive/forum") && !usage.is_favorite("perso/forum"));
        usage.forget("archive/forum");
        assert!(!usage.is_favorite("archive/forum"));
    }

    #[test]
    fn follows_what_someone_else_renamed_or_removed() {
        let change_in = |space: &str, message: &str| Event {
            space: space.into(),
            commit: Commit {
                id: String::new(),
                author: "Camille".into(),
                date: 0,
                message: message.into(),
            },
        };
        let commit = |message: &str| change_in("", message);
        let mut usage = Usage::default();
        for path in [
            "clients",
            "clients/indigo/ovh",
            "clients/vela/ovh",
            "nordlys/ovh",
            "perso/forum",
        ] {
            usage.set_favorite(path, true);
        }
        // Newest first. The folder "clients/indigo" moved twice; the entry
        // "clients" did not move with it.
        let received = [
            commit("Rename archives/indigo to archives/2026/indigo"),
            commit("Remove perso/forum"),
            // A shared folder says its names without its own.
            change_in("nordlys", "Rename ovh to prod/ovh"),
            commit("Edit clients/vela/ovh: password"),
            commit("Rename clients/indigo to archives/indigo"),
        ];
        let now = [
            "clients",
            "clients/vela/ovh",
            "archives/2026/indigo/ovh",
            "nordlys/prod/ovh",
        ];
        usage.follow(&received, |path| now.contains(&path));
        for path in now {
            assert!(usage.is_favorite(path), "{path}");
        }
        assert_eq!(usage.records.len(), now.len());
    }

    #[test]
    fn reads_a_file_from_before_the_favorites() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("usage.json");
        fs::write(
            &file,
            r#"{"perso/github": {"count": 3, "last_used": 42, "has_otp": true}}"#,
        )
        .unwrap();
        let usage = Usage::load(&file);
        let record = usage.record("perso/github").unwrap();
        assert_eq!((record.count, record.favorite), (3, false));
        assert_eq!(record.site, None);
        // What an entry does not have is not written.
        Usage::update(&file, |usage| usage.mark_used("perso/github", 43)).unwrap();
        assert!(!fs::read_to_string(&file).unwrap().contains("favorite"));
    }

    #[test]
    fn learns_the_website_but_not_the_rest_of_the_address() {
        let mut usage = Usage::default();
        let secret =
            Secret::parse("hunter2\nurl: https://ada:s3cret@hooks.example.com/T01/B02?key=abc");
        usage.learn("a", &secret);
        usage.learn("b", &Secret::parse("hunter2"));
        let site = |path| usage.record(path).unwrap().site.clone();
        assert_eq!(site("a").as_deref(), Some("https://hooks.example.com"));
        assert_eq!(site("b").as_deref(), Some(""));
    }

    #[test]
    fn a_broken_file_is_an_empty_history() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("usage.json");
        fs::write(&file, "not json").unwrap();
        assert!(Usage::load(&file).record("a").is_none());
    }

    #[test]
    fn a_broken_file_is_set_aside_before_the_next_change() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("usage.json");
        // Written by hand, with a comma too many: the favorites are there.
        let broken = r#"{"perso/github": {"favorite": true},}"#;
        fs::write(&file, broken).unwrap();
        Usage::update(&file, |usage| usage.mark_used("a", 42)).unwrap();
        assert!(Usage::load(&file).record("a").is_some());
        let aside = folder.path().join("usage.broken.json");
        assert_eq!(fs::read_to_string(aside).unwrap(), broken);
    }
}
