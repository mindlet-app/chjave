//! Remembering which entries are used, to show them first.
//!
//! This is a small JSON file kept outside the store. It holds entry names,
//! counts and dates, never a secret. It also notes what is only known once
//! an entry was decrypted, and says nothing about its value: whether it has
//! a two-factor code, the host of its address, and for a secret for
//! developers the name of its variable and its expiry. That is what lists,
//! reminders and the browser are given without decrypting the whole store.

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::dev::{Day, Expiry};
use crate::error::Result;
use crate::secret::Secret;
use crate::site::Address;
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
    /// The host of its address: `github.com`. Never the whole address,
    /// which can carry a token. `crate::site::Address` reads it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub site: Option<String>,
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

/// The usage file, loaded in memory.
#[derive(Debug, Clone, Default)]
pub struct Usage {
    file: PathBuf,
    records: BTreeMap<String, Record>,
}

impl Usage {
    /// Loads the file. A missing or unreadable file is an empty history:
    /// losing it only costs the order of the list.
    pub fn load(file: impl Into<PathBuf>) -> Self {
        let file = file.into();
        let records = fs::read(&file)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self { file, records }
    }

    pub fn save(&self) -> Result<()> {
        if let Some(folder) = self.file.parent() {
            fs::create_dir_all(folder)?;
        }
        let json = serde_json::to_vec_pretty(&self.records).map_err(std::io::Error::other)?;
        // Write beside, then rename: the file is never half written.
        let temporary = self.file.with_extension("json.tmp");
        fs::write(&temporary, json)?;
        fs::rename(&temporary, &self.file)?;
        Ok(())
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
    /// site, its variable, its expiry. Names and dates only, never a value.
    pub fn learn(&mut self, path: &str, secret: &Secret) {
        let record = self.records.entry(path.to_string()).or_default();
        record.has_otp = Some(secret.has_otp());
        record.env = secret.env().map(str::to_string);
        record.expires = secret.expires().map(str::to_string);
        record.site = Address::in_secret(secret).map(|address| address.to_string());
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

    /// Puts the used entries first, most relevant first, and leaves the
    /// others after them in the order given.
    pub fn sort(&self, entries: &mut [Entry], now: u64) {
        // `sort_by` is stable: equal scores keep their order.
        entries.sort_by(|a, b| {
            self.score(&b.path, now)
                .total_cmp(&self.score(&a.path, now))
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
        let mut usage = Usage::load(&file);
        usage.mark_used("mindlet/github", 42);
        usage.set_has_otp("mindlet/github", true);
        usage.save().unwrap();

        let loaded = Usage::load(&file);
        let record = loaded.record("mindlet/github").unwrap();
        assert_eq!(
            (record.count, record.last_used, record.has_otp),
            (1, 42, Some(true))
        );
    }

    #[test]
    fn learns_the_variable_and_the_expiry_but_never_the_value() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("usage.json");
        let mut usage = Usage::load(&file);
        let secret = Secret::parse("sk_test_123\nenv: STRIPE_SECRET_KEY\nexpires: 2027-03-01");
        usage.learn("mindlet/dev/stripe-test", &secret);
        usage.learn("perso/github.com", &Secret::parse("hunter2"));
        usage.save().unwrap();

        let saved = fs::read_to_string(&file).unwrap();
        assert!(saved.contains("STRIPE_SECRET_KEY") && !saved.contains("sk_test_123"));
        let loaded = Usage::load(&file);
        let dev: Vec<&str> = loaded.dev_secrets().map(|(path, _)| path).collect();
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
    fn learns_the_host_of_an_address_and_nothing_more() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("usage.json");
        let mut usage = Usage::load(&file);
        let secret = Secret::parse("hunter2\nurl: https://GitHub.com/reset?token=t0k3n");
        usage.learn("perso/github", &secret);
        usage.save().unwrap();

        let saved = fs::read_to_string(&file).unwrap();
        assert!(!saved.contains("t0k3n"), "{saved}");
        let site = |usage: &Usage| usage.record("perso/github").unwrap().site.clone();
        assert_eq!(site(&Usage::load(&file)).as_deref(), Some("github.com"));

        // An address removed from the entry is forgotten here too.
        usage.learn("perso/github", &Secret::parse("hunter2"));
        assert_eq!(site(&usage), None);
    }

    #[test]
    fn a_broken_file_is_an_empty_history() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("usage.json");
        fs::write(&file, "not json").unwrap();
        assert!(Usage::load(&file).record("a").is_none());
    }
}
