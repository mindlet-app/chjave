//! The past of an entry: all its versions, whatever name it had, and how
//! to bring back one that was deleted.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use super::{Store, Version};
use crate::attachment::owners;
use crate::change::{Change, Kind};
use crate::error::Result;
use crate::files::write_atomically;
use crate::git::Commit;
use crate::secret::Secret;
use crate::space::{Space, full_name};
use zeroize::Zeroizing;

/// More changes than a store will ever have. Git wants a number.
const ALL: usize = i32::MAX as usize;

/// Why an entry is no longer where it was.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Gone {
    /// It was deleted, alone or with its folder.
    Removed(Commit),
    /// It has another name now.
    Moved { to: String, commit: Commit },
}

impl Store {
    /// The versions of an entry, newest first, under all the names it had.
    ///
    /// [`Store::versions`] asks Git to follow the renames, and Git does it
    /// by comparing contents. An entry that moved to a folder with other
    /// readers was encrypted again: nothing looks alike, and its past would
    /// stop at the move. Here the message of the move tells where it was.
    pub fn past(&self, path: &str) -> Result<Vec<Version>> {
        let mut past = self.versions(path)?;
        while let Some(oldest) = past.last() {
            let space = self.space_of(&oldest.space)?;
            let Some(before) = name_before(&oldest.commit.message, space.inside(&oldest.path))
            else {
                break;
            };
            let earlier = self.versions_until(&space, &before, &oldest.commit.id)?;
            if earlier.is_empty() {
                break;
            }
            // Each turn goes strictly back in time: this ends.
            past.extend(earlier);
        }
        Ok(past)
    }

    /// The versions of what `space` called `name`, before the change
    /// `commit` that moved it away: another entry may have taken the name
    /// since.
    fn versions_until(&self, space: &Space, name: &str, commit: &str) -> Result<Vec<Version>> {
        let older: HashSet<String> = space
            .repository
            .log(ALL, Some(&file_of(name)))?
            .into_iter()
            .map(|commit| commit.id)
            .skip_while(|id| id != commit)
            .skip(1)
            .collect();
        let mut versions = self.versions(&full_name(&space.folder, name))?;
        versions.retain(|version| {
            if version.space == space.folder {
                older.contains(&version.commit.id)
            } else {
                // What the store kept before the folder had its own
                // repository is older than all this space holds.
                version.space.is_empty()
            }
        });
        Ok(versions)
    }

    /// What became of an entry the store had once. `None` when it is still
    /// there, or never was.
    pub fn gone(&self, path: &str) -> Result<Option<Gone>> {
        if self.contains(path) {
            return Ok(None);
        }
        self.file(path)?;
        let space = self.space_of(path)?;
        let name = space.inside(path);
        let Some(commit) = space.repository.log(1, Some(&file_of(name)))?.pop() else {
            return Ok(None);
        };
        // The store stopped following a folder that got its own repository,
        // and that is no longer on this machine: nothing was deleted.
        if Change::read(&commit.message).kind == Kind::Opened {
            return Ok(None);
        }
        Ok(Some(match name_after(&commit.message, name) {
            Some(to) => Gone::Moved {
                to: full_name(&space.folder, &to),
                commit,
            },
            None => Gone::Removed(commit),
        }))
    }

    /// Makes an entry what it was in a version, to the letter: a key file
    /// too comes back as it was written. An entry that was deleted is there
    /// again with its files, for the people who read its folder today.
    /// History is not rewritten: this is a new change. Gives back the
    /// fields that changed; all those the version has when the entry was
    /// gone.
    pub fn bring_back(&self, path: &str, version: &Version) -> Result<Vec<&'static str>> {
        // Checks the name as for any entry: no way out of the store.
        self.file(&version.path)?;
        let encrypted = self.file_in_version(&version.path, &version.commit.id)?;
        let plaintext = self.backend.crypto.decrypt(&encrypted)?;
        let text = Zeroizing::new(String::from_utf8_lossy(&plaintext).into_owned());
        let old = Secret::parse(&text);
        if !self.contains(path) {
            let file = self.file(path)?;
            let readers = self.recipients(path)?;
            let encrypted = self.backend.crypto.encrypt(&plaintext, &readers)?;
            let mut files = vec![(file, encrypted)];
            for (file, encrypted) in self.files_lost_with(path)? {
                let encrypted = self.for_todays_readers(&file, encrypted);
                files.push((file, encrypted));
            }
            let paths: Vec<&Path> = files.iter().map(|(file, _)| file.as_path()).collect();
            files
                .iter()
                .try_for_each(|(file, encrypted)| {
                    if let Some(folder) = file.parent() {
                        fs::create_dir_all(folder)?;
                    }
                    write_atomically(file, encrypted)
                })
                .and_then(|()| {
                    self.record(&paths, |space| format!("Restore {}", space.inside(path)))
                })
                // Nothing was there: all of it, or nothing.
                .inspect_err(|_| {
                    for file in &paths {
                        let _ = fs::remove_file(file);
                        self.prune(file);
                    }
                })?;
            return Ok(old.changed_fields(&Secret::default()));
        }
        let changed = old.changed_fields(&self.read(path)?);
        if !changed.is_empty() {
            self.write_bytes(path, &plaintext, |name| {
                format!("Restore {name}: {}", changed.join(", "))
            })?;
        }
        Ok(changed)
    }

    /// Brings back what was deleted under this name, an entry or a folder,
    /// as it was just before. One change per entry. Gives those that are
    /// there again; none when nothing was deleted.
    pub fn undelete(&self, path: &str) -> Result<Vec<String>> {
        let path = path.trim_matches('/');
        let lost = match self.gone(path)? {
            Some(Gone::Removed(_)) => vec![path.to_string()],
            _ => self.lost_with(path)?,
        };
        let mut back = Vec::new();
        for path in lost {
            if let Some(version) = self.past(&path)?.first() {
                self.bring_back(&path, version)?;
                back.push(path);
            }
        }
        Ok(back)
    }

    /// The entries a folder lost the last time it was deleted, alone or with
    /// the folder it was in, sorted. Empty when it never was.
    pub fn lost_with(&self, folder: &str) -> Result<Vec<String>> {
        let folder = folder.trim_matches('/');
        let space = self.space_of(folder)?;
        let name = space.inside(folder);
        if name.is_empty() || !space.repository.exists() {
            return Ok(Vec::new());
        }
        let prefix = format!("{name}/");
        let mut lost: Vec<String> = space
            .repository
            .touched()?
            .into_iter()
            .find(|(commit, _)| {
                let change = Change::read_about(&commit.message, name);
                change.kind == Kind::Removed
                    && replace_start(name, &change.path, &change.path).is_some()
            })
            .map(|(_, files)| files)
            .unwrap_or_default()
            .iter()
            .filter(|file| Path::new(file).starts_with(&prefix))
            .filter_map(|file| file.strip_suffix(".gpg"))
            .map(|inside| full_name(&space.folder, inside))
            .filter(|path| !self.contains(path) && !self.is_attachment(path))
            .collect();
        // The files of an entry come back with it.
        let entries: HashSet<String> = lost.iter().cloned().collect();
        lost.retain(|path| !owners(path).any(|(entry, _)| entries.contains(entry)));
        lost.sort();
        Ok(lost)
    }
}

/// The file of an entry, as its repository names it.
fn file_of(name: &str) -> PathBuf {
    PathBuf::from(format!("{name}.gpg"))
}

/// The name `path` had before the move `message` tells about, if it is one:
/// the move of the entry itself, or of a folder it was in.
fn name_before(message: &str, path: &str) -> Option<String> {
    moves(message).find_map(|(from, to)| replace_start(path, to, from))
}

/// The name `path` took in the move `message` tells about.
fn name_after(message: &str, path: &str) -> Option<String> {
    moves(message).find_map(|(from, to)| replace_start(path, from, to))
}

/// The ways to read "Rename a to b", with the final dot of `pass mv` or
/// without: one, unless a name holds the word " to ".
fn moves(message: &str) -> impl Iterator<Item = (&str, &str)> {
    let rest = message
        .strip_prefix("Rename ")
        .map(|rest| rest.strip_suffix('.').unwrap_or(rest))
        .unwrap_or_default();
    rest.match_indices(" to ")
        .map(move |(at, word)| (&rest[..at], &rest[at + word.len()..]))
        // `pass mv` writes a folder with its slash.
        .map(|(from, to)| (from.trim_end_matches('/'), to.trim_end_matches('/')))
}

/// `path` with `old` replaced by `new`, when it is `old` or inside it.
fn replace_start(path: &str, old: &str, new: &str) -> Option<String> {
    let rest = path.strip_prefix(old)?;
    let is_whole = !old.is_empty() && !new.is_empty() && (rest.is_empty() || rest.starts_with('/'));
    is_whole.then(|| format!("{new}{rest}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    #[test]
    fn a_move_is_read_both_ways() {
        let before = |message, path| name_before(message, path);
        assert_eq!(
            before("Rename perso/ovh to clients/ovh", "clients/ovh").as_deref(),
            Some("perso/ovh")
        );
        // A folder that moved, and the dot of `pass mv`.
        assert_eq!(
            before("Rename clients/ to old/clients.", "old/clients/a/ovh").as_deref(),
            Some("clients/a/ovh")
        );
        // The names may hold spaces, and even the word that splits them.
        assert_eq!(before("Rename a to b to c", "c").as_deref(), Some("a to b"));
        assert_eq!(
            before("Rename perso/ovh to clients/ovh", "clients/ovh2"),
            None
        );
        assert_eq!(before("Edit clients/ovh", "clients/ovh"), None);
        assert_eq!(
            name_after("Rename clients to old/clients", "clients/ovh").as_deref(),
            Some("old/clients/ovh")
        );
    }

    /// A store with a history and files that hold no secret. `None` when
    /// Git is missing: the test is skipped.
    fn store(directory: &Path) -> Option<Store> {
        let git = |arguments: &[&str]| {
            Command::new("git")
                .arg("-C")
                .arg(directory)
                .args(arguments)
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .status()
                .is_ok_and(|status| status.success())
        };
        if !git(&["init", "--quiet", "--initial-branch=main"]) {
            return None;
        }
        assert!(git(&["config", "user.name", "Ada"]));
        assert!(git(&["config", "user.email", "ada@example.com"]));
        Some(Store::open(directory).unwrap())
    }

    /// Writes files that look encrypted: nothing in common between two of
    /// them, so that Git cannot see a rename.
    fn change(store: &Store, message: &str, written: &[(&str, &str)], removed: &[&str]) {
        let mut files = Vec::new();
        for (path, content) in written {
            let file = store.file(path).unwrap();
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(&file, content.repeat(40)).unwrap();
            files.push(file);
        }
        for path in removed {
            let file = store.file(path).unwrap();
            fs::remove_file(&file).unwrap();
            store.prune(&file);
            files.push(file);
        }
        let paths: Vec<&Path> = files.iter().map(|file| file.as_path()).collect();
        store.repository().unwrap().commit(&paths, message).unwrap();
    }

    fn messages(versions: &[Version]) -> Vec<(&str, &str)> {
        versions
            .iter()
            .map(|version| (version.path.as_str(), version.commit.message.as_str()))
            .collect()
    }

    #[test]
    fn the_past_goes_through_a_move_that_encrypted_again() {
        let directory = tempfile::tempdir().unwrap();
        let Some(store) = store(directory.path()) else {
            return;
        };
        change(&store, "Add perso/café", &[("perso/café", "abc\n")], &[]);
        change(
            &store,
            "Rename perso/café to clients/café",
            &[("clients/café", "xyz\n")],
            &["perso/café"],
        );
        // The old name is taken again: that is another entry.
        change(&store, "Add perso/café", &[("perso/café", "123\n")], &[]);
        change(
            &store,
            "Rename clients to old/clients",
            &[("old/clients/café", "789\n")],
            &["clients/café"],
        );

        // What Git alone sees, then the whole past.
        assert_eq!(store.versions("old/clients/café").unwrap().len(), 1);
        assert_eq!(
            messages(&store.past("old/clients/café").unwrap()),
            [
                ("old/clients/café", "Rename clients to old/clients"),
                ("clients/café", "Rename perso/café to clients/café"),
                ("perso/café", "Add perso/café"),
            ]
        );
        assert_eq!(store.past("perso/café").unwrap()[0].path, "perso/café");
    }

    #[test]
    fn what_is_no_longer_there_says_why() {
        let directory = tempfile::tempdir().unwrap();
        let Some(store) = store(directory.path()) else {
            return;
        };
        change(
            &store,
            "Import 4 entries",
            &[
                ("a/one", "1\n"),
                ("a/sub/two", "2\n"),
                ("b/three", "3\n"),
                ("subject", "5\n"),
            ],
            &[],
        );
        assert_eq!(store.gone("a/one").unwrap(), None);
        assert_eq!(store.gone("a/never").unwrap(), None);
        change(
            &store,
            "Rename b/three to a/three",
            &[("a/three", "4\n")],
            &["b/three"],
        );
        let Some(Gone::Moved { to, .. }) = store.gone("b/three").unwrap() else {
            panic!("it moved");
        };
        assert_eq!(to, "a/three");

        store.remove_folder("a").unwrap();
        let Some(Gone::Removed(commit)) = store.gone("a/one").unwrap() else {
            panic!("it was deleted");
        };
        assert_eq!(commit.message, "Remove a");
        assert_eq!(
            store.lost_with("a").unwrap(),
            ["a/one", "a/sub/two", "a/three"]
        );
        assert!(store.lost_with("b").unwrap().is_empty());
        assert_eq!(store.lost_with("a/sub").unwrap(), ["a/sub/two"]);
        // Its versions are still known: this is what brings it back.
        assert_eq!(store.past("a/three").unwrap().len(), 2);
    }
}
