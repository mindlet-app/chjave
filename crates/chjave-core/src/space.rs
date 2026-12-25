//! Spaces: several Git repositories in one store.
//!
//! `pass` lets a folder of the store be a repository of its own: what
//! changes under it is committed there, and nowhere else. Chjave calls such
//! a folder a space. It is how a team shares `acme/` while each person
//! keeps the rest to themselves: whoever reaches the repository of a space
//! sees the names in that folder, not those of the store around it.
//!
//! The store itself is the first space, named "". The others are folders
//! that hold a `.git`; the repository of the store ignores them. A space
//! knows its entries by their name inside it ("clients/ovh"), because each
//! person may have put it in another folder: its commits are written that
//! way, and read back with the folder in front.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::panic::resume_unwind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use crate::attachment::SUFFIX;
use crate::change::{Change, FIRST_OF_SPACE, Kind};
use crate::error::{Error, Result};
use crate::files::write_atomically;
use crate::git::{Commit, Repository, SyncReport, SyncStatus};
use crate::store::{Store, files_in, write_ids};
use crate::text::plain;

/// Where a space keeps the public keys of its people, so that nobody has to
/// send a file: hidden, so `pass` does not take it for a folder of entries.
const KEYS_FOLDER: &str = ".public-keys";

/// What follows this line in `.git/info/exclude` is Chjave's.
const EXCLUDED: &str = "# Chjave: the shared folders of this machine";

/// A repository of the store.
#[derive(Debug, Clone)]
pub struct Space {
    /// The folder: "acme". "" is the store itself.
    pub folder: String,
    pub repository: Repository,
}

/// A change, and the space it was made in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    pub space: String,
    pub commit: Commit,
}

impl Space {
    /// The store itself, not one of its folders.
    pub fn is_store(&self) -> bool {
        self.folder.is_empty()
    }

    /// The name this space knows `path` by: "clients/ovh" for
    /// "acme/clients/ovh". "" for the folder of the space.
    pub fn inside<'a>(&self, path: &'a str) -> &'a str {
        if self.is_store() {
            return path;
        }
        path.strip_prefix(&self.folder)
            .map_or(path, |rest| rest.trim_start_matches('/'))
    }

    /// True when `path` is kept in the history of this space, and not in
    /// that of a folder further in.
    pub(crate) fn owns(&self, store: &Store, path: &str) -> bool {
        store
            .space_of(path)
            .is_ok_and(|space| space.folder == self.folder)
    }

    /// True when `path`, an entry or a folder, belongs to the folder of
    /// this space.
    fn holds(&self, path: &str) -> bool {
        self.is_store()
            || path
                .strip_prefix(&self.folder)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    }
}

/// The name in the store of what `space` calls `inside`.
pub fn full_name(space: &str, inside: &str) -> String {
    match (space.is_empty(), inside.is_empty() || inside == "/") {
        (true, _) => inside.to_string(),
        (false, true) => space.to_string(),
        (false, false) => format!("{space}/{inside}"),
    }
}

/// The name to propose for the space at `url`: "clients" for
/// "https://github.com/aurore/pass-clients.git", the name of the repository
/// without the "pass-" Chjave puts there. It may not be a name a folder can
/// have (see [`crate::store::is_valid_name`]).
pub fn suggested_name(url: &str) -> &str {
    let url = url.trim().trim_end_matches('/');
    let last = url.rsplit(['/', ':']).next().unwrap_or(url);
    let last = last.strip_suffix(".git").unwrap_or(last);
    last.strip_prefix("pass-").unwrap_or(last)
}

/// The name to propose for the repository of a folder: "pass-societe" for
/// "travail/Société", which GitHub accepts. Empty when no letter of it can
/// be kept: the person has to choose.
pub fn suggested_repository(folder: &str) -> String {
    let name = folder.rsplit('/').next().unwrap_or(folder);
    let plain: String = name.chars().map(plain).collect();
    let words: Vec<&str> = plain
        .split(|letter: char| !letter.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    if words.is_empty() {
        return String::new();
    }
    format!("pass-{}", words.join("-"))
}

/// What [`Store::sync`] received, the newest first in each space.
pub fn received(results: &[(String, Result<SyncReport>)]) -> Vec<Event> {
    results
        .iter()
        .filter_map(|(space, result)| Some((space, result.as_ref().ok()?)))
        .flat_map(|(space, report)| {
            report.received.iter().map(|commit| Event {
                space: space.clone(),
                commit: commit.clone(),
            })
        })
        .collect()
}

impl Event {
    /// What the change did, with the names the store uses.
    pub fn change(&self) -> Change {
        self.with_full_names(Change::read(&self.commit.message))
    }

    /// The same, when it is about `path`, an entry or a folder of the store:
    /// see [`Change::read_about`].
    pub fn change_about(&self, path: &str) -> Change {
        let name = if self.space.is_empty() {
            path
        } else {
            path.strip_prefix(&self.space)
                .and_then(|rest| rest.strip_prefix('/'))
                .unwrap_or("/")
        };
        self.with_full_names(Change::read_about(&self.commit.message, name))
    }

    fn with_full_names(&self, mut change: Change) -> Change {
        if self.space.is_empty() {
            return change;
        }
        match change.kind {
            // A number, or nothing.
            Kind::Imported | Kind::Other => {}
            Kind::Settled => {
                let names: Vec<String> = change
                    .path
                    .split(", ")
                    .map(|path| full_name(&self.space, path))
                    .collect();
                change.path = names.join(", ");
            }
            Kind::Renamed => {
                change.path = full_name(&self.space, &change.path);
                change.previous = full_name(&self.space, &change.previous);
            }
            Kind::Added
            | Kind::Edited
            | Kind::Removed
            | Kind::Restored
            | Kind::Shared
            | Kind::Unshared
            | Kind::Opened
            | Kind::Joined
            | Kind::Left
            | Kind::FileAdded
            | Kind::FileReplaced
            | Kind::FileRemoved
            | Kind::FileRenamed => change.path = full_name(&self.space, &change.path),
        }
        change
    }
}

impl Store {
    /// Every space: the store, then its folders with a repository, sorted.
    pub fn spaces(&self) -> Result<Vec<Space>> {
        let mut folders = vec![String::new()];
        folders.extend(self.space_folders()?);
        folders
            .into_iter()
            .map(|folder| {
                Ok(Space {
                    repository: self.backend().repository(&self.directory(&folder))?,
                    folder,
                })
            })
            .collect()
    }

    /// The folders with a repository of their own, sorted. Reads folders
    /// only: Git is not needed.
    pub fn space_folders(&self) -> Result<Vec<String>> {
        Ok(self.contents()?.spaces)
    }

    /// The space an entry or a folder belongs to, whether it exists yet or
    /// not.
    pub fn space_of(&self, path: &str) -> Result<Space> {
        let path = path.trim_matches('/');
        let mut found = String::new();
        let mut current = String::new();
        for part in path.split('/').filter(|part| !part.is_empty()) {
            if !current.is_empty() {
                current.push('/');
            }
            current.push_str(part);
            if self.directory(&current).join(".git").exists() {
                found.clone_from(&current);
                break;
            }
        }
        Ok(Space {
            repository: self.backend().repository(&self.directory(&found))?,
            folder: found,
        })
    }

    /// Commits `files` in the space each belongs to. `message` is asked for
    /// each space, to name things as that space knows them. A store without
    /// Git is still a store: nothing happens.
    pub(crate) fn record(&self, files: &[&Path], message: impl Fn(&Space) -> String) -> Result<()> {
        let spaces = match self.spaces() {
            Ok(spaces) => spaces,
            Err(Error::GitMissing) => return Ok(()),
            Err(error) => return Err(error),
        };
        let mut by_space: BTreeMap<usize, Vec<&Path>> = BTreeMap::new();
        for file in files {
            let name = self.name_of(file);
            // The store holds everything: the folder that holds it too wins.
            let index = spaces
                .iter()
                .enumerate()
                .skip(1)
                .find(|(_, space)| space.holds(&name))
                .map_or(0, |(index, _)| index);
            by_space.entry(index).or_default().push(file);
        }
        // The spaces first, the store last: when an entry leaves the store
        // for a space, it is safe there before it is gone from here.
        for (index, files) in by_space.into_iter().rev() {
            let space = &spaces[index];
            space.repository.commit(&files, &message(space))?;
        }
        Ok(())
    }

    /// Exchanges every space with its remote, side by side: most of the time
    /// goes in waiting for a server. One that fails does not keep the others
    /// waiting: each has its own result. Those without a remote are left out.
    pub fn sync(&self) -> Result<Vec<(String, Result<SyncReport>)>> {
        let spaces = self.spaces()?;
        let exchanged = side_by_side(&spaces, self.backend().exchanges_at_once(), |space| {
            self.sync_space(space)
        });
        let results = spaces
            .into_iter()
            .zip(exchanged)
            .filter_map(|(space, result)| match result {
                Err(Error::NoRemote | Error::NotARepository) => None,
                result => Some((space.folder, result)),
            })
            .collect();
        // What came may say that a space left another device.
        self.exclude_spaces()?;
        Ok(results)
    }

    /// Two people who add a file with the same name are not asked to choose:
    /// both files are kept.
    fn sync_space(&self, space: &Space) -> Result<SyncReport> {
        match space.repository.sync() {
            Err(Error::Conflict) if self.settle_files_alone(space)? => space.repository.sync(),
            result => result,
        }
    }

    /// Where every space stands against its remote. No network.
    pub fn space_statuses(&self) -> Result<Vec<(String, SyncStatus)>> {
        let spaces = self.spaces()?;
        // Git takes a few milliseconds each time: they are asked together.
        let statuses = side_by_side(&spaces, spaces.len(), |space| space.repository.status());
        spaces
            .into_iter()
            .zip(statuses)
            .map(|(space, status)| Ok((space.folder, status?)))
            .collect()
    }

    /// The last `limit` changes, newest first: those of every space, or with
    /// `path`, those of one entry with its files, or of a folder.
    pub fn history(&self, limit: usize, path: Option<&str>) -> Result<Vec<Event>> {
        let mut events = Vec::new();
        let mut add = |space: &Space, file: Option<&Path>| -> Result<()> {
            let commits = space.repository.log(limit, file)?;
            events.extend(commits.into_iter().map(|commit| Event {
                space: space.folder.clone(),
                commit,
            }));
            Ok(())
        };
        match path {
            None => {
                for space in self.spaces()? {
                    add(&space, None)?;
                }
            }
            Some(path) => {
                let space = self.space_of(path)?;
                let is_entry = self.contains(path);
                let file = |name: &str| match (is_entry, name.is_empty()) {
                    (true, _) => PathBuf::from(format!("{name}.gpg")),
                    (false, true) => PathBuf::from("."),
                    (false, false) => PathBuf::from(name),
                };
                add(&space, Some(&file(space.inside(path))))?;
                if is_entry {
                    let files = format!("{}{SUFFIX}", space.inside(path));
                    add(&space, Some(Path::new(&files)))?;
                }
                // Before the folder had its own repository, the store kept
                // its history.
                if !space.is_store() {
                    add(&self.space_of("")?, Some(&file(path)))?;
                }
                // A folder may hold some with a repository of their own.
                let inside = format!("{}/", path.trim_matches('/'));
                for space in self.spaces()? {
                    if !is_entry && space.folder.starts_with(&inside) {
                        add(&space, None)?;
                    }
                }
            }
        }
        events.sort_by_key(|event| std::cmp::Reverse(event.commit.date));
        // A move of the entry with its files was found twice.
        let mut known = HashSet::new();
        events.retain(|event| known.insert(event.commit.id.clone()));
        events.truncate(limit);
        Ok(events)
    }

    /// The changes waiting to be sent, newest first.
    pub fn unsent(&self) -> Result<Vec<Event>> {
        let mut events = Vec::new();
        for space in self.spaces()? {
            events.extend(space.repository.unsent()?.into_iter().map(|commit| Event {
                space: space.folder.clone(),
                commit,
            }));
        }
        events.sort_by_key(|event| std::cmp::Reverse(event.commit.date));
        Ok(events)
    }

    /// Gives `folder` a repository of its own, so that it can be shared
    /// without the rest of the store. Its people stay the same. The folder
    /// is created if it does not exist.
    ///
    /// The new repository starts today: the names and old versions the
    /// store kept until now stay in the store, which stops following the
    /// folder. If anything fails, everything is put back.
    ///
    /// `keys` are the public keys of its people, with their fingerprints:
    /// the next ones find there what they need to write.
    pub fn create_space(&self, folder: &str, keys: &[(String, Vec<u8>)]) -> Result<()> {
        let folder = folder.trim_matches('/');
        let directory = self.checked_directory(folder)?;
        self.refuse_overlap(folder)?;
        let (_, recipients) = self.folder_recipients(folder)?;
        let was_there = directory.is_dir();
        fs::create_dir_all(&directory)?;
        let list = directory.join(".gpg-id");
        let had_list = list.is_file();
        let repository = self.backend().repository(&directory)?;
        let created = (|| {
            if !had_list {
                write_ids(&list, &recipients)?;
            }
            for (fingerprint, key) in keys {
                let file = self.space_key_file(folder, fingerprint)?;
                fs::create_dir_all(directory.join(KEYS_FOLDER))?;
                write_atomically(&file, key)?;
            }
            // Only what belongs to the store: not a stray ".DS_Store".
            let files: Vec<PathBuf> = files_in(&directory)?
                .into_iter()
                .filter(|file| is_kept(file))
                .collect();
            let files: Vec<&Path> = files.iter().map(PathBuf::as_path).collect();
            repository.init()?;
            repository.commit(&files, FIRST_OF_SPACE)?;
            self.ignore(folder, &format!("Give {folder} its own repository"))
        })();
        if created.is_err() {
            // The folder had no repository when we came: this one is ours.
            let _ = fs::remove_dir_all(directory.join(".git"));
            let _ = fs::remove_dir_all(directory.join(KEYS_FOLDER));
            if !had_list {
                let _ = fs::remove_file(&list);
            }
            if !was_there {
                let _ = fs::remove_dir(&directory);
            }
        }
        created
    }

    /// Links a space to an empty remote repository, and sends it there.
    pub fn connect_space(&self, folder: &str, url: &str) -> Result<()> {
        let space = self.space_of(folder)?;
        if space.folder != folder.trim_matches('/') {
            return Err(Error::NotARepository);
        }
        space.repository.connect(url)
    }

    /// Brings a shared folder someone else created: the repository at `url`
    /// becomes the space `folder`, a name nothing uses yet.
    pub fn join_space(&self, url: &str, folder: &str) -> Result<()> {
        let folder = folder.trim_matches('/');
        let directory = self.checked_directory(folder)?;
        self.refuse_overlap(folder)?;
        if directory.exists() {
            return Err(Error::EntryExists {
                path: folder.to_string(),
            });
        }
        // Beside its final place, under a hidden name: nothing shows until
        // it is known to be a store.
        let arriving = self
            .root()
            .join(format!(".chjave-joining-{}", std::process::id()));
        let _ = fs::remove_dir_all(&arriving);
        let joined = (|| {
            let repository = self.backend().clone_repository(url, &arriving)?;
            repository.settle_branch()?;
            if !arriving.join(".gpg-id").is_file() {
                return Err(Error::NotAStore);
            }
            if let Some(parent) = directory.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::rename(&arriving, &directory)?;
            self.ignore(folder, &format!("Join {folder}"))
        })();
        if joined.is_err() {
            let _ = fs::remove_dir_all(&arriving);
        }
        joined
    }

    /// Takes a space off this machine, once its remote has everything. The
    /// remote is asked now: what is here may be the last copy. Refused when
    /// it does not answer, or while something was not sent.
    pub fn leave_space(&self, folder: &str) -> Result<()> {
        let space = self.whole_space(folder)?;
        match space.repository.sync() {
            Err(Error::NoRemote) => return Err(Error::Unsent),
            result => result?,
        };
        let status = space.repository.status()?;
        if status.upstream.is_none() || status.ahead > 0 || status.uncommitted > 0 {
            return Err(Error::Unsent);
        }
        self.drop_space(folder)
    }

    /// The same without asking the remote: for one that is gone, or that no
    /// longer lets this person in. What only this machine had is lost.
    pub fn drop_space(&self, folder: &str) -> Result<()> {
        let folder = self.whole_space(folder)?.folder;
        let directory = self.checked_directory(&folder)?;
        fs::remove_dir_all(&directory)?;
        self.prune(&directory);
        self.stop_ignoring(&folder, &format!("Leave {folder}"))?;
        self.exclude_spaces()
    }

    /// The shared folders the store knows of that are not on this machine:
    /// the person has them on another one, or had them here. Read in what
    /// the store ignores, since that travels with it.
    pub fn absent_spaces(&self) -> Result<Vec<String>> {
        let mut absent: Vec<String> = self
            .ignored_text()?
            .lines()
            .filter_map(ignored_folder)
            .filter(|folder| !self.directory(folder).exists())
            .collect();
        absent.sort();
        absent.dedup();
        Ok(absent)
    }

    /// The space whose folder is exactly `folder`.
    fn whole_space(&self, folder: &str) -> Result<Space> {
        let folder = folder.trim_matches('/');
        let space = self.space_of(folder)?;
        if folder.is_empty() || space.folder != folder {
            return Err(Error::NotARepository);
        }
        Ok(space)
    }

    /// Gives the folder of a space another name, on this machine only: the
    /// others keep theirs.
    pub(crate) fn move_space(&self, from: &str, to: &str) -> Result<()> {
        let source = self.checked_directory(from)?;
        let target = self.checked_directory(to)?;
        self.refuse_overlap(to)?;
        if target.exists() {
            return Err(Error::EntryExists {
                path: to.to_string(),
            });
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::rename(&source, &target)?;
        self.prune(&source);
        let text = self.ignored_text()?;
        let old = ignore_line(from);
        let new = ignore_line(to);
        let mut lines: Vec<&str> = text.lines().filter(|line| *line != old).collect();
        lines.push(&new);
        self.write_ignored(&(lines.join("\n") + "\n"))?;
        self.commit_ignored(&format!("Rename {from} to {to}"))?;
        self.exclude_spaces()
    }

    /// A space cannot hold another, nor be inside one.
    fn refuse_overlap(&self, folder: &str) -> Result<()> {
        let overlaps = self.space_folders()?.into_iter().any(|space| {
            space == folder
                || space.starts_with(&format!("{folder}/"))
                || folder.starts_with(&format!("{space}/"))
        });
        if overlaps {
            return Err(Error::SpaceOverlap {
                path: folder.to_string(),
            });
        }
        Ok(())
    }

    // ------------------------------------------------ what the store ignores

    /// The repository of the store stops following `folder`.
    fn ignore(&self, folder: &str, message: &str) -> Result<()> {
        let before = self.ignored_text()?;
        let line = ignore_line(folder);
        if !before.lines().any(|known| known == line) {
            let mut after = before.clone();
            if !after.is_empty() && !after.ends_with('\n') {
                after.push('\n');
            }
            after.push_str(&line);
            after.push('\n');
            self.write_ignored(&after)?;
        }
        let store = self.repository()?;
        if !store.exists() {
            return Ok(());
        }
        let forgotten = store.forget(folder, &[Path::new(".gitignore")], message);
        if forgotten.is_err() {
            let _ = self.write_ignored(&before);
        }
        forgotten
    }

    fn stop_ignoring(&self, folder: &str, message: &str) -> Result<()> {
        let line = ignore_line(folder);
        let kept: Vec<String> = self
            .ignored_text()?
            .lines()
            .filter(|known| *known != line)
            .map(|known| format!("{known}\n"))
            .collect();
        self.write_ignored(&kept.concat())?;
        self.commit_ignored(message)
    }

    /// Keeps the spaces of this machine out of the store, whatever its
    /// `.gitignore` says. That file is the same on all the devices of a
    /// person: taking a space off the iPhone removes a line the Mac still
    /// needs. Git reads `info/exclude` as well, which stays on one machine.
    fn exclude_spaces(&self) -> Result<()> {
        if !self.root().join(".git").is_dir() {
            return Ok(());
        }
        let ignored = self.ignored_text()?;
        let missing: Vec<String> = self
            .space_folders()?
            .iter()
            .map(|folder| ignore_line(folder))
            .filter(|line| !ignored.lines().any(|known| known == line))
            .collect();
        let file = self.root().join(".git/info/exclude");
        let before = fs::read_to_string(&file).unwrap_or_default();
        let theirs = before.split(EXCLUDED).next().unwrap_or_default();
        let mut after = theirs.to_string();
        if !missing.is_empty() {
            if !after.is_empty() && !after.ends_with('\n') {
                after.push('\n');
            }
            after.push_str(&format!("{EXCLUDED}\n{}\n", missing.join("\n")));
        }
        if after == before {
            return Ok(());
        }
        fs::create_dir_all(self.root().join(".git/info"))?;
        write_atomically(&file, after.as_bytes())
    }

    fn commit_ignored(&self, message: &str) -> Result<()> {
        self.repository()?
            .commit(&[Path::new(".gitignore")], message)
    }

    fn ignored_text(&self) -> Result<String> {
        match fs::read_to_string(self.root().join(".gitignore")) {
            Ok(text) => Ok(text),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
            Err(error) => Err(error.into()),
        }
    }

    fn write_ignored(&self, text: &str) -> Result<()> {
        let file = self.root().join(".gitignore");
        if text.is_empty() {
            return match fs::remove_file(&file) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.into()),
                _ => Ok(()),
            };
        }
        write_atomically(&file, text.as_bytes())
    }

    // ------------------------------------------ the public keys of a space

    /// The public keys a space carries, each as an exported key with the
    /// fingerprint its file is named after. Whoever is in the folder, and
    /// whoever asks to be.
    pub fn space_keys(&self, folder: &str) -> Result<Vec<(String, Vec<u8>)>> {
        let keys = self.directory(folder.trim_matches('/')).join(KEYS_FOLDER);
        let mut files: Vec<PathBuf> = match fs::read_dir(keys) {
            Ok(items) => items.flatten().map(|item| item.path()).collect(),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(error.into()),
        };
        files.retain(|file| file.extension().is_some_and(|extension| extension == "asc"));
        files.sort();
        files
            .into_iter()
            .map(|file| {
                let name = file.file_stem().unwrap_or_default();
                Ok((name.to_string_lossy().to_uppercase(), fs::read(&file)?))
            })
            .collect()
    }

    /// Puts a public key in a space, for the others to find. `message` says
    /// why. Nothing is encrypted for it yet: that is a person's decision.
    pub fn put_space_key(
        &self,
        folder: &str,
        fingerprint: &str,
        key: &[u8],
        message: &str,
    ) -> Result<()> {
        let file = self.space_key_file(folder, fingerprint)?;
        if let Some(parent) = file.parent() {
            fs::create_dir_all(parent)?;
        }
        write_atomically(&file, key)?;
        self.space_of(folder)?.repository.commit(&[&file], message)
    }

    /// Where a space keeps the key `fingerprint`.
    pub(crate) fn space_key_file(&self, folder: &str, fingerprint: &str) -> Result<PathBuf> {
        let valid = !fingerprint.is_empty() && fingerprint.chars().all(|c| c.is_ascii_hexdigit());
        if !valid {
            return Err(Error::NoKeyFound);
        }
        Ok(self
            .directory(folder.trim_matches('/'))
            .join(KEYS_FOLDER)
            .join(format!("{}.asc", fingerprint.to_uppercase())))
    }
}

/// What `work` gives for each of `items`, in their order, with up to
/// `at_once` of them under way at the same time.
fn side_by_side<T: Sync, R: Send>(
    items: &[T],
    at_once: usize,
    work: impl Fn(&T) -> R + Sync,
) -> Vec<R> {
    if at_once < 2 || items.len() < 2 {
        return items.iter().map(work).collect();
    }
    let next = AtomicUsize::new(0);
    // Each takes the next one as soon as it is free.
    let worker = || {
        let mut done = Vec::new();
        loop {
            let index = next.fetch_add(1, Ordering::Relaxed);
            let Some(item) = items.get(index) else {
                return done;
            };
            done.push((index, work(item)));
        }
    };
    let mut done = thread::scope(|scope| {
        let workers: Vec<_> = (0..at_once.min(items.len()))
            .map(|_| scope.spawn(worker))
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| worker.join().unwrap_or_else(|panic| resume_unwind(panic)))
            .collect::<Vec<_>>()
    });
    done.sort_by_key(|(index, _)| *index);
    done.into_iter().map(|(_, result)| result).collect()
}

/// A file `pass` or Chjave put in the store.
pub(crate) fn is_kept(file: &Path) -> bool {
    let is_list = file.file_name().is_some_and(|name| name == ".gpg-id");
    is_list
        || file
            .extension()
            .is_some_and(|extension| extension == "gpg" || extension == "asc")
}

/// The line of `.gitignore` for a folder of the store, and for nothing else:
/// the first "/" ties it to the root, and what Git reads as a pattern is
/// escaped.
fn ignore_line(folder: &str) -> String {
    let mut line = String::from("/");
    for character in folder.chars() {
        if matches!(character, '*' | '?' | '[' | '\\') {
            line.push('\\');
        }
        line.push(character);
    }
    line.push('/');
    line
}

/// The folder an [`ignore_line`] names. None for a line of another kind,
/// which someone wrote for something else.
fn ignored_folder(line: &str) -> Option<String> {
    let inside = line.strip_prefix('/')?.strip_suffix('/')?;
    let mut folder = String::new();
    let mut characters = inside.chars();
    while let Some(character) = characters.next() {
        match character {
            '\\' => folder.push(characters.next()?),
            '*' | '?' | '[' => return None,
            _ => folder.push(character),
        }
    }
    let is_folder = folder
        .split('/')
        .all(|part| !part.is_empty() && !part.starts_with('.'));
    is_folder.then_some(folder)
}

/// The versions of an entry kept by its space, then those the store kept
/// before the folder had its own repository.
impl Store {
    pub(crate) fn versions_across(&self, path: &str) -> Result<Vec<crate::store::Version>> {
        let space = self.space_of(path)?;
        let read = |space: &Space, name: &str| -> Result<Vec<crate::store::Version>> {
            Ok(space
                .repository
                .versions(Path::new(&format!("{name}.gpg")))?
                .into_iter()
                .map(|version| {
                    let inside = version.file.strip_suffix(".gpg").unwrap_or(&version.file);
                    crate::store::Version {
                        path: full_name(&space.folder, inside),
                        space: space.folder.clone(),
                        commit: version.commit,
                    }
                })
                .collect())
        };
        let mut versions = read(&space, space.inside(path))?;
        if !space.is_store() {
            let older = read(&self.space_of("")?, path)?;
            if !older.is_empty()
                && versions
                    .last()
                    .is_some_and(|version| version.commit.message == FIRST_OF_SPACE)
            {
                // The same content, copied when the space was made.
                versions.pop();
            }
            versions.extend(older);
        }
        Ok(versions)
    }

    /// The encrypted file `path` had in `commit`, whichever repository of
    /// the store knows that commit.
    pub(crate) fn file_in_version(&self, path: &str, commit: &str) -> Result<Vec<u8>> {
        let space = self.space_of(path)?;
        let found = space
            .repository
            .file_at(commit, &format!("{}.gpg", space.inside(path)));
        match found {
            Err(Error::Git { .. }) if !space.is_store() => {
                self.repository()?.file_at(commit, &format!("{path}.gpg"))
            }
            found => found,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_space_takes_the_name_of_its_repository() {
        for (url, name) in [
            ("aurore/pass-clients", "clients"),
            ("https://github.com/aurore/pass-clients.git", "clients"),
            ("https://github.com/aurore/pass-clients/ ", "clients"),
            ("git@example.com:secrets.git", "secrets"),
            ("/srv/git/equipe/", "equipe"),
            ("", ""),
        ] {
            assert_eq!(suggested_name(url), name, "{url}");
        }
    }

    #[test]
    fn a_change_of_a_space_is_said_with_the_names_of_the_store() {
        let event = |message: &str| Event {
            space: "acme".to_string(),
            commit: Commit {
                id: String::new(),
                author: String::new(),
                date: 0,
                message: message.to_string(),
            },
        };
        assert_eq!(event("Add clients/ovh").change().path, "acme/clients/ovh");
        let renamed = event("Rename a to b/c").change();
        assert_eq!(
            (renamed.previous.as_str(), renamed.path.as_str()),
            ("acme/a", "acme/b/c")
        );
        assert_eq!(event("Settle a, b").change().path, "acme/a, acme/b");
        assert_eq!(event("Import 12 entries").change().path, "12");
        // A name with a space, once known.
        let added = event("Add my bank");
        assert_eq!(added.change().kind, Kind::Other);
        assert_eq!(added.change_about("acme/my bank").path, "acme/my bank");
        assert_eq!(added.change_about("my bank").kind, Kind::Other);
        // The whole space is "/" for itself.
        assert_eq!(event("Share / with Nour Test").change().path, "acme");
        assert_eq!(event(FIRST_OF_SPACE).change().path, "acme");
    }

    #[test]
    fn a_repository_takes_the_name_of_its_folder() {
        for (folder, name) in [
            ("clients", "pass-clients"),
            ("travail/Société Générale", "pass-societe-generale"),
            ("R&D (2026)", "pass-r-d-2026"),
            ("日本", ""),
        ] {
            assert_eq!(suggested_repository(folder), name, "{folder}");
        }
    }

    #[test]
    fn side_by_side_keeps_the_order_and_the_limit() {
        let items: Vec<u64> = (0..12).collect();
        let (under_way, most) = (AtomicUsize::new(0), AtomicUsize::new(0));
        let work = |item: &u64| {
            let now = under_way.fetch_add(1, Ordering::SeqCst) + 1;
            most.fetch_max(now, Ordering::SeqCst);
            // The first ones end last.
            thread::sleep(std::time::Duration::from_millis(24 - 2 * item));
            under_way.fetch_sub(1, Ordering::SeqCst);
            item * 10
        };
        let expected: Vec<u64> = items.iter().map(|item| item * 10).collect();
        assert_eq!(side_by_side(&items, 4, work), expected);
        assert_eq!(most.swap(0, Ordering::SeqCst), 4);
        assert_eq!(side_by_side(&items, 1, work), expected);
        assert_eq!(most.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn only_the_folder_meant_is_ignored() {
        assert_eq!(ignore_line("acme"), "/acme/");
        assert_eq!(ignore_line("a/b*[c]"), "/a/b\\*\\[c]/");
        assert_eq!(ignored_folder("/a/b\\*\\[c]/").as_deref(), Some("a/b*[c]"));
        for other in ["*.log", "/build", "/a*/", "node_modules/", "/.cache/", "//"] {
            assert_eq!(ignored_folder(other), None, "{other}");
        }
    }
}
