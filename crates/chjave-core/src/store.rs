//! The password store on disk: a folder of `.gpg` files, as `pass` made it.
//!
//! One file per entry. Its path is the entry's name. A `.gpg-id` file says
//! who each folder is encrypted for. If the folder is a Git repository,
//! every change is committed.

mod attachments;
mod moving;
mod past;
mod removal;

use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::attachment::quarantine;
use crate::backend::Backend;
use crate::change::Change;
use crate::error::{Error, Result};
use crate::files::{Before, put_back, write_atomically};
use crate::git::{Commit, Repository, Side};
use crate::secret::Secret;
use crate::space::{Event, Space, full_name};
use zeroize::Zeroizing;

pub use attachments::Attachment;
pub use past::Gone;

/// The keys a `.gpg-id` lists, without comments. None when there is no
/// such file, or it lists nothing.
fn read_ids(file: &Path) -> Option<Vec<String>> {
    let text = fs::read_to_string(file).ok()?;
    let keys: Vec<String> = text
        .lines()
        .map(|line| line.split('#').next().unwrap_or_default().trim())
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect();
    (!keys.is_empty()).then_some(keys)
}

/// Writes the keys `recipients` in a `.gpg-id`. In one step: half a list, or
/// an empty one, would hand the folder to the readers of the one above.
pub(crate) fn write_ids(file: &Path, recipients: &[String]) -> Result<()> {
    write_atomically(file, (recipients.join("\n") + "\n").as_bytes())
}

/// An entry this Mac and the remote both changed: a person chooses what
/// stays, field by field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conflict {
    pub path: String,
    /// This Mac's side; None when it deleted the entry.
    pub mine: Option<Side>,
    /// The remote's side; None when it deleted the entry.
    pub theirs: Option<Side>,
    /// Where both sides last agreed; None when the entry did not exist.
    pub base: Option<Side>,
}

/// One state of an entry, as the history keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    pub commit: Commit,
    /// The name the entry had then: a rename since does not lose its past.
    pub path: String,
    /// The space whose history holds it, "" for the store itself.
    pub space: String,
}

impl Version {
    /// What the change that made it did, with the names the store uses.
    pub fn change(&self) -> Change {
        Event {
            space: self.space.clone(),
            commit: self.commit.clone(),
        }
        .change_about(&self.path)
    }
}

/// One entry of the store, such as "mindlet/github".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Full path inside the store: "mindlet/github".
    pub path: String,
    /// Folder part: "mindlet". Empty for an entry at the root.
    pub folder: String,
    /// Last part: "github".
    pub name: String,
}

impl Entry {
    pub(crate) fn from_path(path: String) -> Self {
        let (folder, name) = match path.rsplit_once('/') {
            Some((folder, name)) => (folder.to_string(), name.to_string()),
            None => (String::new(), path.clone()),
        };
        Self { path, folder, name }
    }
}

/// Lists every entry of a password store, sorted by path. The files kept
/// with an entry are not entries: see `crate::attachment`.
pub fn list_entries(root: &Path) -> io::Result<Vec<Entry>> {
    let mut paths = Vec::new();
    walk(root, root, &mut paths)?;
    paths.sort();
    Ok(paths.into_iter().map(Entry::from_path).collect())
}

fn walk(root: &Path, dir: &Path, entries: &mut Vec<String>) -> io::Result<()> {
    for item in fs::read_dir(dir)? {
        let path = item?.path();

        let hidden = path
            .file_name()
            .is_some_and(|name| name.to_string_lossy().starts_with('.'));
        if hidden {
            continue;
        }

        if path.is_dir() {
            if !attachments::holds_files_of_an_entry(&path) {
                walk(root, &path, entries)?;
            }
        } else if path.extension().is_some_and(|ext| ext == "gpg")
            && let Ok(relative) = path.strip_prefix(root)
        {
            entries.push(relative.with_extension("").display().to_string());
        }
    }
    Ok(())
}

/// Every file under `folder`, `.gpg-id` included, sorted. Skips `.git`.
pub(crate) fn files_in(folder: &Path) -> io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    let mut folders = vec![folder.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for item in fs::read_dir(&folder)? {
            let path = item?.path();
            if !path.is_dir() {
                files.push(path);
            } else if path.file_name().is_none_or(|name| name != ".git") {
                folders.push(path);
            }
        }
    }
    files.sort();
    Ok(files)
}

/// A password store, opened.
#[derive(Debug, Clone)]
pub struct Store {
    root: PathBuf,
    backend: Backend,
}

impl Store {
    /// Where the store is unless told otherwise: `$PASSWORD_STORE_DIR`, as
    /// `pass` reads it, else `~/.password-store`.
    pub fn default_root() -> PathBuf {
        if let Some(root) = env::var_os("PASSWORD_STORE_DIR") {
            return root.into();
        }
        let home = env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
        home.join(".password-store")
    }

    /// Opens the store at `root`, with GnuPG and Git as programs. It must
    /// exist.
    pub fn open(root: impl Into<PathBuf>) -> Result<Self> {
        Self::open_with(root, Backend::programs())
    }

    /// Opens the store at `root`, encrypted and kept in history by `backend`.
    pub fn open_with(root: impl Into<PathBuf>, backend: Backend) -> Result<Self> {
        let root = root.into();
        if !root.is_dir() {
            return Err(Error::StoreMissing { path: root });
        }
        Ok(Self { root, backend })
    }

    /// Creates an empty store encrypted for `recipients`, optionally as a
    /// Git repository. Does nothing to a store that already exists.
    pub fn create(root: impl Into<PathBuf>, recipients: &[String], with_git: bool) -> Result<Self> {
        Self::create_with(root, recipients, with_git, Backend::programs())
    }

    /// [`Store::create`], with `backend`.
    pub fn create_with(
        root: impl Into<PathBuf>,
        recipients: &[String],
        with_git: bool,
        backend: Backend,
    ) -> Result<Self> {
        let root = root.into();
        if recipients.is_empty() {
            return Err(Error::NoRecipients);
        }
        fs::create_dir_all(&root)?;
        let id_file = root.join(".gpg-id");
        if !id_file.exists() {
            write_ids(&id_file, recipients)?;
        }
        let store = Self { root, backend };
        if with_git {
            let repository = store.repository()?;
            repository.init()?;
            repository.commit(&[Path::new(".gpg-id")], "Create the password store")?;
        }
        Ok(store)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn backend(&self) -> &Backend {
        &self.backend
    }

    /// Every entry, sorted by path.
    pub fn entries(&self) -> Result<Vec<Entry>> {
        list_entries(&self.root).map_err(|source| Error::StoreUnreadable {
            path: self.root.clone(),
            source,
        })
    }

    /// Every folder that holds at least one entry, sorted.
    pub fn folders(&self) -> Result<Vec<String>> {
        let mut folders: Vec<String> = self
            .entries()?
            .into_iter()
            .map(|entry| entry.folder)
            .filter(|folder| !folder.is_empty())
            .collect();
        // The entries of a folder are not all next to each other: those of
        // the folders inside come between them.
        folders.sort();
        folders.dedup();
        Ok(folders)
    }

    pub fn contains(&self, path: &str) -> bool {
        self.file(path).is_ok_and(|file| file.is_file())
    }

    /// Decrypts an entry. GnuPG may ask for the passphrase.
    pub fn read(&self, path: &str) -> Result<Secret> {
        Ok(Secret::parse(&self.read_text(path)?))
    }

    /// Decrypts an entry and gives its text exactly as written, as
    /// `pass show` prints it: what a key file or a JSON credential needs.
    /// Wiped from memory when dropped.
    pub fn read_text(&self, path: &str) -> Result<Zeroizing<String>> {
        let file = self.file(path)?;
        if !file.is_file() {
            return Err(Error::EntryNotFound {
                path: path.to_string(),
            });
        }
        let plaintext = self.decrypt_file(&file)?;
        Ok(Zeroizing::new(
            String::from_utf8_lossy(&plaintext).into_owned(),
        ))
    }

    /// Adds a new entry. Fails if the name is taken.
    pub fn add(&self, path: &str, secret: &Secret) -> Result<()> {
        if self.contains(path) {
            return Err(Error::EntryExists {
                path: path.to_string(),
            });
        }
        self.write(path, secret, |name| format!("Add {name}"))
    }

    /// Adds many entries in one change: what an import from another
    /// password manager writes. Fails before writing anything if a name is
    /// invalid or taken; if encrypting one fails, the files already
    /// written are removed.
    pub fn import(&self, entries: &[(String, Secret)]) -> Result<()> {
        let mut files = Vec::new();
        for (path, _) in entries {
            if self.contains(path) {
                return Err(Error::EntryExists { path: path.clone() });
            }
            let file = self.file(path)?;
            if files.contains(&file) {
                return Err(Error::EntryExists { path: path.clone() });
            }
            files.push(file);
        }
        for ((path, secret), file) in entries.iter().zip(&files) {
            let written = (|| {
                let recipients = self.recipients(path)?;
                if let Some(folder) = file.parent() {
                    fs::create_dir_all(folder)?;
                }
                self.encrypt_to(file, secret.to_text().as_bytes(), &recipients)
            })();
            if let Err(error) = written {
                for file in &files {
                    let _ = fs::remove_file(file);
                    self.prune(file);
                }
                return Err(error);
            }
        }
        let paths: Vec<&Path> = files.iter().map(PathBuf::as_path).collect();
        self.record(&paths, |space| match entries {
            [(path, _)] => format!("Add {}", space.inside(path)),
            _ => {
                let here = entries.iter().filter(|(path, _)| space.owns(self, path));
                match here.clone().count() {
                    1 => {
                        let path = here.map(|(path, _)| path.as_str()).next();
                        format!("Add {}", space.inside(path.unwrap_or_default()))
                    }
                    count => format!("Import {count} entries"),
                }
            }
        })
    }

    /// Adds a new entry whose text is kept exactly as given: a key file, a
    /// JSON credential, as `pass insert -m` would. Fails if the name is taken.
    pub fn add_text(&self, path: &str, text: &str) -> Result<()> {
        if self.contains(path) {
            return Err(Error::EntryExists {
                path: path.to_string(),
            });
        }
        self.write_text(path, text, |name| format!("Add {name}"))
    }

    /// Replaces the content of an entry. `changed` names the fields that
    /// differ ("password", "username"…), never their values: it goes into
    /// the history, in clear.
    pub fn update(&self, path: &str, secret: &Secret, changed: &[&str]) -> Result<()> {
        if !self.contains(path) {
            return Err(Error::EntryNotFound {
                path: path.to_string(),
            });
        }
        self.write(path, secret, |name| {
            if changed.is_empty() {
                format!("Edit {name}")
            } else {
                format!("Edit {name}: {}", changed.join(", "))
            }
        })
    }

    /// The versions of an entry, newest first: one per change, across its
    /// renames. Empty when the store has no history.
    pub fn versions(&self, path: &str) -> Result<Vec<Version>> {
        self.file(path)?;
        self.versions_across(path)
    }

    /// Decrypts an entry as it was in a version. `path` is its name then.
    pub fn read_version(&self, path: &str, commit: &str) -> Result<Secret> {
        // Checks the name as for any entry: no way out of the store.
        self.file(path)?;
        let encrypted = self.file_in_version(path, commit)?;
        let plaintext = self.backend.crypto.decrypt(&encrypted)?;
        Ok(Secret::parse(&String::from_utf8_lossy(&plaintext)))
    }

    /// Brings back some fields of an old version. History is not rewritten:
    /// this is a new change, "Restore mindlet/github: password". `fields`
    /// are names as in [`Secret::changed_fields`]. Gives back those that
    /// really changed: none when the entry already had those values.
    pub fn restore(
        &self,
        path: &str,
        version: &Version,
        fields: &[&str],
    ) -> Result<Vec<&'static str>> {
        let current = self.read(path)?;
        let old = self.read_version(&version.path, &version.commit.id)?;
        let mut restored = current.clone();
        for field in fields {
            match *field {
                "password" => restored.password.clone_from(&old.password),
                "username" => restored.username.clone_from(&old.username),
                "url" => restored.url.clone_from(&old.url),
                "otp" => restored.otp_uri.clone_from(&old.otp_uri),
                "env" => restored.env.clone_from(&old.env),
                "expires" => restored.expires.clone_from(&old.expires),
                "notes" => restored.notes.clone_from(&old.notes),
                _ => {}
            }
        }
        let changed = restored.changed_fields(&current);
        if !changed.is_empty() {
            self.write(path, &restored, |name| {
                format!("Restore {name}: {}", changed.join(", "))
            })?;
        }
        Ok(changed)
    }

    /// The entries this Mac and the remote both changed since the last
    /// sync, after a sync stopped on a conflict.
    pub fn conflicts(&self) -> Result<Vec<Conflict>> {
        let mut found = Vec::new();
        for space in self.spaces()? {
            let conflicts = match space.repository.conflicts() {
                // Nobody to disagree with.
                Err(Error::NoRemote) => continue,
                conflicts => conflicts?,
            };
            found.extend(conflicts.into_iter().filter_map(|conflict| {
                // Nobody can choose between two files field by field:
                // `settle` keeps both.
                if self.is_file_conflict(&space, &conflict) {
                    return None;
                }
                let inside = conflict.file.strip_suffix(".gpg")?;
                Some(Conflict {
                    path: full_name(&space.folder, inside),
                    mine: conflict.mine,
                    theirs: conflict.theirs,
                    base: conflict.base,
                })
            }));
        }
        Ok(found)
    }

    /// Settles a conflict: merges the remote's history with this Mac's,
    /// each conflicting entry written as chosen (None removes it), in one
    /// commit. A file both sides changed is kept twice. The sync can then
    /// send it. Nothing is lost: both sides stay in the history. If anything
    /// is left unsettled, nothing changes.
    ///
    /// Each space is settled on its own: a choice about one does not wait
    /// for another.
    pub fn settle(&self, choices: &[(String, Option<Secret>)]) -> Result<()> {
        for space in self.spaces()? {
            let here: Vec<&(String, Option<Secret>)> = choices
                .iter()
                .filter(|(path, _)| space.owns(self, path))
                .collect();
            if !here.is_empty() {
                self.settle_in(&space, &here)?;
            }
        }
        Ok(())
    }

    pub(crate) fn settle_in(
        &self,
        space: &Space,
        choices: &[&(String, Option<Secret>)],
    ) -> Result<()> {
        let repository = &space.repository;
        let files: Vec<_> = repository
            .conflicts()?
            .into_iter()
            .filter(|conflict| self.is_file_conflict(space, conflict))
            .collect();
        repository.begin_merge()?;
        let settled = (|| {
            for (path, secret) in choices {
                let file = self.file(path)?;
                match secret {
                    Some(secret) => {
                        let recipients = self.recipients(path)?;
                        if let Some(folder) = file.parent() {
                            fs::create_dir_all(folder)?;
                        }
                        self.encrypt_to(&file, secret.to_text().as_bytes(), &recipients)?;
                        repository.stage(&file, true)?;
                    }
                    None => {
                        repository.stage(&file, false)?;
                        self.prune(&file);
                    }
                }
            }
            let mut names: Vec<&str> = choices.iter().map(|(path, _)| space.inside(path)).collect();
            for conflict in &files {
                let entry = self.settle_file(space, conflict)?;
                if !names.contains(&entry) {
                    names.push(entry);
                }
            }
            repository.finish_merge(&format!("Settle {}", names.join(", ")))
        })();
        if settled.is_err() {
            repository.abort_merge();
        }
        settled
    }

    /// Deletes an entry with its files, and the folders left empty by it.
    pub fn remove(&self, path: &str) -> Result<()> {
        let file = self.file(path)?;
        if !file.is_file() {
            return Err(Error::EntryNotFound {
                path: path.to_string(),
            });
        }
        let mut files = vec![file];
        files.extend(self.files_kept_with(path)?);
        self.delete(files, path)
    }

    /// Gives an entry another name, in the same folder or another one, as
    /// `pass mv` does. When the new folder is encrypted for other keys, the
    /// entry is decrypted and encrypted again for them; otherwise the file
    /// only moves. Its files go with it. Fails if the new name is taken.
    pub fn rename(&self, from: &str, to: &str) -> Result<()> {
        let source = self.file(from)?;
        let target = self.file(to)?;
        if !source.is_file() {
            return Err(Error::EntryNotFound {
                path: from.to_string(),
            });
        }
        if from == to {
            return Ok(());
        }
        if target.exists() {
            return Err(Error::EntryExists {
                path: to.to_string(),
            });
        }
        let mut moves = vec![self.plan_move(source, target, None)?];
        moves.extend(self.plan_files(from, to)?);
        self.carry_out(&moves, |space| self.rename_message(space, from, to))
    }

    /// The message `pass mv` writes, without its final dot. When a name
    /// leaves a space for another, each says only what it sees: a shared
    /// folder never learns where an entry came from.
    fn rename_message(&self, space: &Space, from: &str, to: &str) -> String {
        let (before, after) = (space.inside(from), space.inside(to));
        match (space.owns(self, from), space.owns(self, to)) {
            (true, false) => format!("Remove {before}"),
            (false, true) => format!("Add {after}"),
            _ => format!("Rename {before} to {after}"),
        }
    }

    /// Gives a folder another name or place, with everything in it:
    /// "clients" to "mindlet/clients". One commit. If the new folder exists,
    /// the entries join those already there. Returns each entry's old and
    /// new name.
    ///
    /// Its own `.gpg-id` moves with it. Without one, the entries follow the
    /// list of their new place: those whose readers change are encrypted
    /// again. Everything is checked and decrypted before the first file
    /// moves; if writing fails halfway, every file goes back.
    pub fn rename_folder(&self, from: &str, to: &str) -> Result<Vec<(String, String)>> {
        let from = from.trim_matches('/');
        let to = to.trim_matches('/');
        let invalid = |path: &str| Error::InvalidName {
            path: path.to_string(),
        };
        if from.is_empty() || to.is_empty() {
            return Err(invalid(to));
        }
        let source = self.folder_path(from)?;
        let target = self.folder_path(to)?;
        if !source.is_dir() {
            return Err(Error::EntryNotFound {
                path: from.to_string(),
            });
        }
        if source == target {
            return Ok(Vec::new());
        }
        // A folder cannot go inside itself.
        if target.starts_with(&source) {
            return Err(invalid(to));
        }
        let spaces = self.space_folders()?;
        if spaces.iter().any(|space| space == from) {
            // A shared folder moves with its repository. What it holds
            // keeps its names there, and its readers.
            let entries = self.entries()?;
            self.move_space(from, to)?;
            return Ok(entries
                .into_iter()
                .filter_map(|entry| {
                    let inside = entry.path.strip_prefix(from)?.strip_prefix('/')?;
                    Some((entry.path.clone(), format!("{to}/{inside}")))
                })
                .collect());
        }
        if spaces
            .iter()
            .any(|space| space.starts_with(&format!("{from}/")))
        {
            return Err(Error::SpaceOverlap {
                path: from.to_string(),
            });
        }

        // What moves: every file, `.gpg-id` included, and for an entry whose
        // readers change, its content for the new ones.
        let mut moves = Vec::new();
        let mut renamed = Vec::new();
        for before in files_in(&source)? {
            let inside = before.strip_prefix(&source).unwrap_or(&before);
            let after = target.join(inside);
            let new_name = format!("{to}/{}", inside.with_extension("").display());
            let is_entry = before.extension().is_some_and(|ext| ext == "gpg");
            if after.exists() {
                // What is not part of the store (".DS_Store") stays behind.
                if !is_entry && before.file_name().is_none_or(|name| name != ".gpg-id") {
                    continue;
                }
                return Err(Error::EntryExists { path: new_name });
            }
            let old_name = format!("{from}/{}", inside.with_extension("").display());
            // The files of an entry follow it: they are not entries.
            if is_entry && !self.is_attachment(&old_name) {
                renamed.push((old_name, new_name));
            }
            moves.push(self.plan_move(before, after, Some(&source))?);
        }
        self.carry_out(&moves, |space| self.rename_message(space, from, to))?;
        Ok(renamed)
    }

    /// Removes the folders a deleted or moved `file` left empty, up to the
    /// root. A folder that still holds anything, `.gpg-id` included, stays.
    pub(crate) fn prune(&self, file: &Path) {
        let mut folder = file.parent();
        while let Some(current) = folder
            && current != self.root
            && fs::remove_dir(current).is_ok()
        {
            // `remove_dir` only removes an empty folder: it stops by itself.
            folder = current.parent();
        }
    }

    /// Who `path` is, or would be, encrypted for: the keys listed in the
    /// nearest `.gpg-id`, looking from the entry's folder up to the root.
    pub fn recipients(&self, path: &str) -> Result<Vec<String>> {
        self.recipients_of(&self.file(path)?)
    }

    fn recipients_of(&self, file: &Path) -> Result<Vec<String>> {
        let folder = file.parent().unwrap_or(&self.root);
        self.nearest_ids(folder)
            .map(|(_, keys)| keys)
            .ok_or(Error::NoRecipients)
    }

    /// Who the entries of `folder` are encrypted for, and the folder whose
    /// `.gpg-id` says so: `folder` itself, one above it, or "" for the root.
    pub fn folder_recipients(&self, folder: &str) -> Result<(String, Vec<String>)> {
        let directory = self.folder_path(folder)?;
        let (decided_by, keys) = self.nearest_ids(&directory).ok_or(Error::NoRecipients)?;
        Ok((self.relative(&decided_by), keys))
    }

    /// Every folder with its own `.gpg-id`, and how many keys it lists.
    /// The root is "".
    pub fn id_files(&self) -> Result<Vec<(String, usize)>> {
        let mut found = Vec::new();
        let mut folders = vec![self.root.clone()];
        while let Some(folder) = folders.pop() {
            if let Some(keys) = read_ids(&folder.join(".gpg-id")) {
                found.push((self.relative(&folder), keys.len()));
            }
            for item in fs::read_dir(&folder)?.flatten() {
                let name = item.file_name();
                let is_folder = !name.to_string_lossy().starts_with('.') && item.path().is_dir();
                if is_folder && !attachments::holds_files_of_an_entry(&item.path()) {
                    folders.push(item.path());
                }
            }
        }
        found.sort();
        Ok(found)
    }

    /// Writes who `folder` is encrypted for, then encrypts again every
    /// entry this list decides: those of the folder and of its subfolders
    /// without a `.gpg-id` of their own, with their files. One commit,
    /// `message`. Returns how many entries were encrypted again.
    ///
    /// Everything is decrypted in memory first: if one entry cannot be,
    /// nothing changes. If writing fails halfway, the previous files come
    /// back.
    ///
    /// `also` are files already changed for the same reason: recorded with
    /// the rest, and given back with it.
    pub(crate) fn reencrypt(
        &self,
        folder: &str,
        recipients: &[String],
        also: &[Before],
        message: impl Fn(&Space) -> String,
    ) -> Result<usize> {
        self.encrypt_again(folder, recipients, also, message)
            .inspect_err(|_| put_back(also))
    }

    fn encrypt_again(
        &self,
        folder: &str,
        recipients: &[String],
        also: &[Before],
        message: impl Fn(&Space) -> String,
    ) -> Result<usize> {
        if recipients.is_empty() {
            return Err(Error::NoRecipients);
        }
        let directory = self.folder_path(folder)?;
        if !directory.is_dir() {
            return Err(Error::EntryNotFound {
                path: folder.to_string(),
            });
        }
        let list = Before::of(&directory.join(".gpg-id"))?;
        let mut affected = Vec::new();
        let mut plaintexts = Vec::new();
        let mut count = 0;
        for file in self.encrypted_files(&directory)? {
            let Some(parent) = file.parent() else {
                continue;
            };
            // A subfolder with its own list keeps it.
            let decided_by = self.nearest_ids(parent).map(|(decided_by, _)| decided_by);
            if decided_by.is_some_and(|decided_by| {
                decided_by != directory && decided_by.starts_with(&directory)
            }) {
                continue;
            }
            plaintexts.push(self.decrypt_file(&file)?);
            if !self.is_attachment(&self.relative(&file)) {
                count += 1;
            }
            affected.push(Before::of(&file)?);
        }

        let changed = (|| {
            write_ids(list.file(), recipients)?;
            for (entry, plaintext) in affected.iter().zip(&plaintexts) {
                let mark = quarantine::read(entry.file());
                self.encrypt_to(entry.file(), plaintext, recipients)?;
                quarantine::keep(mark, entry.file());
            }
            let mut paths = vec![list.file()];
            paths.extend(affected.iter().chain(also).map(Before::file));
            self.record(&paths, message)
        })();
        changed.inspect_err(|_| {
            put_back(&affected);
            let _ = list.put_back();
        })?;
        Ok(count)
    }

    /// The nearest `.gpg-id` that lists keys, from `folder` up to the root:
    /// the folder that holds it, and the keys.
    fn nearest_ids(&self, folder: &Path) -> Option<(PathBuf, Vec<String>)> {
        let mut current = Some(folder);
        while let Some(folder) = current {
            if let Some(keys) = read_ids(&folder.join(".gpg-id")) {
                return Some((folder.to_path_buf(), keys));
            }
            if folder == self.root {
                break;
            }
            current = folder.parent();
        }
        None
    }

    /// The folder `folder` ("" for the root), checked like an entry name.
    fn folder_path(&self, folder: &str) -> Result<PathBuf> {
        let folder = folder.trim_matches('/');
        if folder.is_empty() {
            return Ok(self.root.clone());
        }
        self.file(folder)?;
        // The folder that holds the files of an entry is not one to work in.
        if self.is_attachment(&format!("{folder}/.")) {
            return Err(Error::InvalidName {
                path: folder.to_string(),
            });
        }
        Ok(self.root.join(folder))
    }

    /// The folder `folder` of the store on disk, its name checked. "" is
    /// refused: the store is not one of its folders.
    pub(crate) fn checked_directory(&self, folder: &str) -> Result<PathBuf> {
        if folder.trim_matches('/').is_empty() {
            return Err(Error::InvalidName {
                path: folder.to_string(),
            });
        }
        self.folder_path(folder)
    }

    /// The same for a folder already known to be in the store.
    pub(crate) fn directory(&self, folder: &str) -> PathBuf {
        if folder.is_empty() {
            self.root.clone()
        } else {
            self.root.join(folder)
        }
    }

    /// Where `file` is in the store: "acme/clients/ovh.gpg".
    pub(crate) fn name_of(&self, file: &Path) -> String {
        self.relative(file)
    }

    fn relative(&self, folder: &Path) -> String {
        folder
            .strip_prefix(&self.root)
            .map(|relative| relative.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    /// The repository of the store itself. Its folders may have their own:
    /// see [`Store::space_of`].
    pub fn repository(&self) -> Result<Repository> {
        self.backend.repository(&self.root)
    }

    /// The content of the encrypted `file`. Wiped from memory when dropped.
    fn decrypt_file(&self, file: &Path) -> Result<Zeroizing<Vec<u8>>> {
        let ciphertext = fs::read(file)?;
        self.backend.crypto.decrypt(&ciphertext)
    }

    /// Encrypts `plaintext` for `recipients` into `file`, in one step.
    fn encrypt_to(&self, file: &Path, plaintext: &[u8], recipients: &[String]) -> Result<()> {
        let ciphertext = self.backend.crypto.encrypt(plaintext, recipients)?;
        write_atomically(file, &ciphertext)
    }

    /// `message` is given the name of the entry in its own repository.
    fn write(&self, path: &str, secret: &Secret, message: impl Fn(&str) -> String) -> Result<()> {
        self.write_text(path, &secret.to_text(), message)
    }

    fn write_text(&self, path: &str, text: &str, message: impl Fn(&str) -> String) -> Result<()> {
        self.write_bytes(path, text.as_bytes(), message)
    }

    fn write_bytes(
        &self,
        path: &str,
        content: &[u8],
        message: impl Fn(&str) -> String,
    ) -> Result<()> {
        let file = self.file(path)?;
        let recipients = self.recipients(path)?;
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder)?;
        }
        self.encrypt_to(&file, content, &recipients)?;
        self.record(&[&file], |space| message(space.inside(path)))
    }

    /// The file that holds `path`, after checking the name cannot escape
    /// the store or hide inside it, nor be taken for a file of an entry.
    fn file(&self, path: &str) -> Result<PathBuf> {
        let valid = !path.is_empty()
            && !path.contains('\\')
            && !path.contains('\0')
            && path
                .split('/')
                .all(|part| !part.is_empty() && !part.starts_with('.') && part == part.trim());
        if !valid || self.is_attachment(path) {
            return Err(Error::InvalidName {
                path: path.to_string(),
            });
        }
        Ok(self.root.join(format!("{path}.gpg")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::rehearsal;

    #[test]
    fn lists_only_gpg_files_recursively() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("mindlet")).unwrap();
        fs::create_dir_all(root.join(".git")).unwrap();
        fs::write(root.join("mindlet/github.gpg"), "").unwrap();
        fs::write(root.join("qonto.gpg"), "").unwrap();
        fs::write(root.join(".gpg-id"), "").unwrap();
        fs::write(root.join(".git/config.gpg"), "").unwrap();
        fs::write(root.join("notes.txt"), "").unwrap();

        let entries = list_entries(root).unwrap();
        let paths: Vec<&str> = entries.iter().map(|entry| entry.path.as_str()).collect();
        assert_eq!(paths, ["mindlet/github", "qonto"]);
    }

    /// A store read by "ME", with two entries in `clients`.
    fn two_clients(root: &Path, backend: Backend) -> Store {
        fs::create_dir(root.join("clients")).unwrap();
        fs::write(root.join(".gpg-id"), "ME\n").unwrap();
        for name in ["indigo", "vela"] {
            fs::write(root.join(format!("clients/{name}.gpg")), "for ME: x").unwrap();
        }
        Store::open_with(root, backend).unwrap()
    }

    fn readers() -> Vec<String> {
        ["ME", "ADA"].map(str::to_string).to_vec()
    }

    #[test]
    fn the_list_of_readers_is_replaced_in_one_step() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path();
        let store = two_clients(root, rehearsal::stopping_after(2, || {}));
        // Another name for the same file: it keeps the old list only if the
        // new one is another file, whole before it takes the name.
        let kept = root.join("kept");
        fs::hard_link(root.join(".gpg-id"), &kept).unwrap();
        assert_eq!(
            store
                .reencrypt("", &readers(), &[], |_| String::new())
                .unwrap(),
            2
        );
        assert_eq!(
            fs::read_to_string(root.join(".gpg-id")).unwrap(),
            "ME\nADA\n"
        );
        assert_eq!(fs::read_to_string(kept).unwrap(), "ME\n");
    }

    #[test]
    fn a_change_of_readers_that_stops_halfway_gives_everything_back() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path();
        let store = two_clients(root, rehearsal::stopping_after(1, || {}));
        // A file already changed for the same reason comes back too.
        let key = root.join("key.asc");
        fs::write(&key, "ADA").unwrap();
        let also = [Before::of(&key).unwrap()];
        fs::remove_file(&key).unwrap();
        let stopped = store.reencrypt("clients", &readers(), &also, |_| String::new());
        assert!(stopped.is_err());
        assert!(!root.join("clients/.gpg-id").exists());
        for name in ["indigo", "vela"] {
            let file = root.join(format!("clients/{name}.gpg"));
            assert_eq!(fs::read_to_string(file).unwrap(), "for ME: x");
        }
        assert_eq!(fs::read_to_string(key).unwrap(), "ADA");
    }
}
