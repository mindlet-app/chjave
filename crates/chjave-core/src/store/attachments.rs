//! The files kept with an entry, in the store. See `crate::attachment`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use zeroize::Zeroizing;

use super::moving::Move;
use super::removal::is_part_of_the_store;
use super::{Store, files_in};
use crate::attachment::{
    self, NewFile, SUFFIX, check_name, check_size, free_name, normal, owners, quarantine, same_name,
};
use crate::change::{Change, Kind};
use crate::error::{Error, Result};
use crate::files::write_atomically;
use crate::git::{Commit, Conflict};
use crate::space::Space;

/// A file kept with an entry. Known without decrypting it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attachment {
    /// "contract.pdf". Holds a "/" only if someone made a folder in there
    /// without Chjave.
    pub name: String,
    /// The size of the encrypted file, in bytes: a little more than its own.
    pub size: u64,
    file: PathBuf,
}

/// True for the folder that holds the files of an entry: "a/b.files",
/// beside "a/b.gpg". A folder with its own repository is a space, whatever
/// its name: its entries are never hidden.
pub(super) fn holds_files_of_an_entry(folder: &Path) -> bool {
    folder
        .file_name()
        .and_then(|name| name.to_str()?.strip_suffix(SUFFIX))
        .is_some_and(|entry| {
            !entry.is_empty()
                && folder.with_file_name(format!("{entry}.gpg")).is_file()
                && !folder.join(".git").exists()
        })
}

impl Store {
    /// The files of an entry, by name. Decrypts nothing.
    pub fn attachments(&self, path: &str) -> Result<Vec<Attachment>> {
        if !self.file(path)?.is_file() {
            return Err(Error::EntryNotFound {
                path: path.to_string(),
            });
        }
        let folder = self.files_folder(path);
        let mut found = Vec::new();
        for file in encrypted_files(&folder)? {
            let inside = file.strip_prefix(&folder).unwrap_or(&file);
            found.push(Attachment {
                name: normal(&inside.with_extension("").to_string_lossy()),
                size: fs::metadata(&file)?.len(),
                file,
            });
        }
        found.sort_by_cached_key(|file| (file.name.to_lowercase(), file.name.clone()));
        Ok(found)
    }

    /// One file of an entry.
    pub fn attachment(&self, path: &str, name: &str) -> Result<Attachment> {
        let files = self.attachments(path)?;
        let wanted = normal(name);
        let index = files
            .iter()
            .position(|file| file.name == wanted)
            // As a Mac finds "Contract.pdf" when asked for "contract.pdf".
            .or_else(|| files.iter().position(|file| same_name(&file.name, name)));
        index
            .and_then(|index| files.into_iter().nth(index))
            .ok_or_else(|| Error::AttachmentNotFound {
                name: name.to_string(),
            })
    }

    /// Who added a file, or last replaced it, and when. None when the
    /// history does not say.
    pub fn attachment_change(&self, path: &str, name: &str) -> Result<Option<Commit>> {
        let file = self.attachment(path, name)?.file;
        let space = self.space_of(path)?;
        let name = self.relative(&file);
        let mut versions = space.repository.versions(Path::new(space.inside(&name)))?;
        // Sharing the folder or moving the entry writes the file again:
        // that says nothing of the file.
        let written = versions.iter().position(|version| {
            matches!(
                Change::read(&version.commit.message).kind,
                Kind::FileAdded | Kind::FileReplaced
            )
        });
        let index = written.unwrap_or(versions.len().saturating_sub(1));
        Ok((index < versions.len()).then(|| versions.swap_remove(index).commit))
    }

    /// Decrypts a file, byte for byte. Wiped from memory when dropped.
    pub fn read_attachment(&self, path: &str, name: &str) -> Result<Zeroizing<Vec<u8>>> {
        self.decrypt_file(&self.attachment(path, name)?.file)
    }

    /// Writes a file in clear to `destination`, readable by its owner only.
    /// Unless `overwrite`, fails when something is already there. If the
    /// file came from the internet through this Mac, it is marked again.
    pub fn save_attachment(
        &self,
        path: &str,
        name: &str,
        destination: &Path,
        overwrite: bool,
    ) -> Result<()> {
        let file = self.attachment(path, name)?.file;
        let content = self.decrypt_file(&file)?;
        let mark = quarantine::read(&file);
        attachment::write_out(destination, &content, mark.as_deref(), overwrite)
    }

    /// Keeps files with an entry, encrypted for the same people. Everything
    /// is checked before anything is written: names, sizes, and that a name
    /// already there was meant to be replaced. Those added make one change,
    /// those replaced another.
    pub fn attach(&self, path: &str, files: &[NewFile]) -> Result<()> {
        let mut there = self.attachments(path)?;
        let folder = self.files_folder(path);
        let mut added: Vec<(String, PathBuf, &NewFile)> = Vec::new();
        let mut replaced: Vec<(String, PathBuf, &NewFile)> = Vec::new();
        for file in files {
            check_size(file.content.len() as u64)?;
            let name = check_name(&file.name)?;
            let is_twice = added
                .iter()
                .chain(&replaced)
                .any(|(other, ..)| same_name(other, &name));
            let known = there
                .iter()
                .position(|known| same_name(&known.name, &name))
                .map(|index| there.swap_remove(index));
            match known {
                _ if is_twice => return Err(Error::AttachmentExists { name }),
                Some(known) if file.replace => replaced.push((known.name, known.file, file)),
                Some(_) => return Err(Error::AttachmentExists { name }),
                None => added.push((name.clone(), folder.join(format!("{name}.gpg")), file)),
            }
        }
        self.write_files(path, &added, |entry, names| {
            format!("Add file to {entry}: {names}")
        })?;
        self.write_files(path, &replaced, |entry, names| {
            format!("Replace file in {entry}: {names}")
        })
    }

    fn write_files(
        &self,
        path: &str,
        files: &[(String, PathBuf, &NewFile)],
        message: impl Fn(&str, &str) -> String,
    ) -> Result<()> {
        if files.is_empty() {
            return Ok(());
        }
        let mut before: Vec<(&Path, Option<Vec<u8>>)> = Vec::new();
        let written = (|| {
            for (_, file, new) in files {
                let recipients = self.recipients_of(file)?;
                if let Some(folder) = file.parent() {
                    fs::create_dir_all(folder)?;
                }
                before.push((file, fs::read(file).ok()));
                self.encrypt_to(file, &new.content, &recipients)?;
                quarantine::keep(new.quarantine.clone(), file);
            }
            let paths: Vec<&Path> = files.iter().map(|(_, file, _)| file.as_path()).collect();
            let names: Vec<&str> = files.iter().map(|(name, ..)| name.as_str()).collect();
            self.record(&paths, |space| {
                message(space.inside(path), &names.join(" / "))
            })
        })();
        if written.is_err() {
            for (file, content) in before {
                match content {
                    Some(content) => {
                        let _ = fs::write(file, content);
                    }
                    None => {
                        let _ = fs::remove_file(file);
                    }
                }
                self.prune(file);
            }
        }
        written
    }

    /// Gives a file of an entry another name. Fails if it is taken.
    pub fn rename_attachment(&self, path: &str, from: &str, to: &str) -> Result<()> {
        let to = check_name(to)?;
        let file = self.attachment(path, from)?;
        if file.name == to {
            return Ok(());
        }
        let is_taken = self
            .attachments(path)?
            .iter()
            .any(|other| other.name != file.name && same_name(&other.name, &to));
        if is_taken {
            return Err(Error::AttachmentExists { name: to });
        }
        let target = self.files_folder(path).join(format!("{to}.gpg"));
        let message = |space: &Space| {
            format!(
                "Rename file in {}: {} / {to}",
                space.inside(path),
                file.name
            )
        };
        if same_name(&file.name, &to) {
            // Only the case changes. On a disk that does not see it, Git
            // would not either: it is told that the old name is gone.
            let content = fs::read(&file.file)?;
            let mark = quarantine::read(&file.file);
            let _ = self.space_of(path)?.repository.stage(&file.file, false);
            if file.file.exists() {
                fs::remove_file(&file.file)?;
            }
            // Git may have removed the folder with its last file.
            if let Some(folder) = target.parent() {
                fs::create_dir_all(folder)?;
            }
            write_atomically(&target, &content)?;
            quarantine::keep(mark, &target);
            return self.record(&[&target], message);
        }
        self.carry_out(&[self.plan_move(file.file.clone(), target, None)?], message)
    }

    /// Deletes a file of an entry. The history keeps it.
    pub fn detach(&self, path: &str, name: &str) -> Result<()> {
        let file = self.attachment(path, name)?;
        let content = fs::read(&file.file)?;
        fs::remove_file(&file.file)?;
        self.prune(&file.file);
        self.record(&[&file.file], |space| {
            format!("Remove file from {}: {}", space.inside(path), file.name)
        })
        .inspect_err(|_| {
            if let Some(folder) = file.file.parent() {
                let _ = fs::create_dir_all(folder);
            }
            let _ = fs::write(&file.file, &content);
        })
    }

    /// Brings back a file that was deleted from an entry, as it was just
    /// before, for the people who read the entry today. Fails when the name
    /// is taken, or when the history knows no such file.
    pub fn undelete_attachment(&self, path: &str, name: &str) -> Result<()> {
        let name = check_name(name)?;
        let there = self.attachments(path)?;
        if there.iter().any(|file| same_name(&file.name, &name)) {
            return Err(Error::AttachmentExists { name });
        }
        let file = self.files_folder(path).join(format!("{name}.gpg"));
        let space = self.space_of(path)?;
        let inside = self.relative(&file);
        let versions = space
            .repository
            .versions(Path::new(space.inside(&inside)))?;
        let Some(last) = versions.first() else {
            return Err(Error::AttachmentNotFound { name });
        };
        let encrypted = space.repository.file_at(&last.commit.id, &last.file)?;
        let encrypted = self.for_todays_readers(&file, encrypted);
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder)?;
        }
        write_atomically(&file, &encrypted)?;
        self.record(&[&file], |space| {
            format!("Add file to {}: {name}", space.inside(path))
        })
        .inspect_err(|_| {
            let _ = fs::remove_file(&file);
            self.prune(&file);
        })
    }

    // --------------------------------------------- what follows the entry

    /// True when `path` is a file of an entry, not an entry: "a/b.files/x"
    /// while "a/b" is there.
    pub(crate) fn is_attachment(&self, path: &str) -> bool {
        owners(path).any(|(entry, _)| holds_files_of_an_entry(&self.files_folder(entry)))
    }

    /// True for what was a file of an entry that is no longer there. It
    /// shows as an entry: it would be lost otherwise.
    pub fn is_orphan(&self, path: &str) -> bool {
        owners(path).next().is_some() && !self.is_attachment(path)
    }

    fn files_folder(&self, path: &str) -> PathBuf {
        self.root.join(format!("{path}{SUFFIX}"))
    }

    /// Everything the store keeps in the folder of an entry's files.
    pub(super) fn files_kept_with(&self, path: &str) -> Result<Vec<PathBuf>> {
        let mut files = files_of(&self.files_folder(path))?;
        files.retain(|file| is_part_of_the_store(file));
        Ok(files)
    }

    /// The moves that take the files of the entry `from` to the entry `to`.
    pub(super) fn plan_files(&self, from: &str, to: &str) -> Result<Vec<Move>> {
        let (source, target) = (self.files_folder(from), self.files_folder(to));
        self.files_kept_with(from)?
            .into_iter()
            .map(|before| {
                let after = target.join(before.strip_prefix(&source).unwrap_or(&before));
                if after.exists() {
                    return Err(Error::EntryExists {
                        path: self.relative(&after.with_extension("")),
                    });
                }
                self.plan_move(before, after, Some(&source))
            })
            .collect()
    }

    /// Every encrypted file of `folder` and its subfolders, those of the
    /// entries and those kept with them.
    pub(super) fn encrypted_files(&self, folder: &Path) -> Result<Vec<PathBuf>> {
        Ok(encrypted_files(folder)?)
    }

    /// The files an entry had when it was deleted, as they were: where each
    /// was, and its encrypted content. Those that are there now are left out.
    pub(super) fn files_lost_with(&self, path: &str) -> Result<Vec<(PathBuf, Vec<u8>)>> {
        let space = self.space_of(path)?;
        let repository = &space.repository;
        if !repository.exists() {
            return Ok(Vec::new());
        }
        let name = space.inside(path);
        let entry = PathBuf::from(format!("{name}.gpg"));
        let Some(removal) = repository.log(1, Some(&entry))?.pop() else {
            return Ok(Vec::new());
        };
        let folder = format!("{name}{SUFFIX}/");
        let touched = repository
            .touched()?
            .into_iter()
            .find(|(commit, _)| commit.id == removal.id)
            .map(|(_, files)| files)
            .unwrap_or_default();
        let mut lost = Vec::new();
        for file in touched {
            let on_disk = self.directory(&space.folder).join(&file);
            if !file.starts_with(&folder) || !file.ends_with(".gpg") || on_disk.exists() {
                continue;
            }
            if let Some(last) = repository.versions(Path::new(&file))?.first() {
                lost.push((on_disk, repository.file_at(&last.commit.id, &last.file)?));
            }
        }
        Ok(lost)
    }

    /// `encrypted`, for the people who read `file` today. As it is when it
    /// cannot be decrypted here: that is better than losing it.
    pub(super) fn for_todays_readers(&self, file: &Path, encrypted: Vec<u8>) -> Vec<u8> {
        self.backend
            .crypto
            .decrypt(&encrypted)
            .and_then(|content| {
                let recipients = self.recipients_of(file)?;
                self.backend.crypto.encrypt(&content, &recipients)
            })
            .unwrap_or(encrypted)
    }

    // ------------------------------------------- changed on both sides

    /// True when what both sides changed is a file of an entry, here or on
    /// the other side.
    pub(super) fn is_file_conflict(&self, space: &Space, conflict: &Conflict) -> bool {
        let Some(inside) = conflict.file.strip_suffix(".gpg") else {
            return false;
        };
        owners(inside).any(|(entry, _)| {
            let entry = format!("{entry}.gpg");
            self.directory(&space.folder).join(&entry).is_file()
                || conflict
                    .theirs
                    .as_ref()
                    .is_some_and(|theirs| space.repository.file_at(&theirs.tip, &entry).is_ok())
        })
    }

    /// When a sync of `space` stopped only because of files, settles them.
    /// False when a person has something to choose.
    pub(crate) fn settle_files_alone(&self, space: &Space) -> Result<bool> {
        let conflicts = space.repository.conflicts()?;
        let alone = !conflicts.is_empty()
            && conflicts
                .iter()
                .all(|conflict| self.is_file_conflict(space, conflict));
        if alone {
            self.settle_in(space, &[])?;
        }
        Ok(alone)
    }

    /// Settles a file both sides changed, during a merge. Two contents are
    /// two files: theirs keeps the name, which others already have, and
    /// this Mac's gets "contract (2).pdf". A file only one side deleted
    /// stays. Returns the entry, as `space` names it.
    pub(super) fn settle_file<'a>(&self, space: &Space, conflict: &'a Conflict) -> Result<&'a str> {
        let repository = &space.repository;
        let file = self.directory(&space.folder).join(&conflict.file);
        let content = |side: &Option<crate::git::Side>| {
            side.as_ref()
                .map(|side| repository.file_at(&side.tip, &conflict.file))
                .transpose()
        };
        let keep = |file: &Path, encrypted: Vec<u8>| -> Result<()> {
            if let Some(folder) = file.parent() {
                fs::create_dir_all(folder)?;
            }
            write_atomically(file, &self.for_todays_readers(file, encrypted))?;
            repository.stage(file, true)
        };
        match (content(&conflict.mine)?, content(&conflict.theirs)?) {
            (Some(mine), Some(theirs)) => {
                // Both shared the folder: the same file, encrypted twice.
                let crypto = &self.backend.crypto;
                let is_same = matches!(
                    (crypto.decrypt(&mine), crypto.decrypt(&theirs)),
                    (Ok(mine), Ok(theirs)) if mine == theirs
                );
                keep(&file, theirs)?;
                if !is_same {
                    let folder = file.parent().unwrap_or(&self.root);
                    let taken: Vec<String> = encrypted_files(folder)?
                        .iter()
                        .map(|file| relative_name(folder, file))
                        .collect();
                    let name = free_name(&relative_name(folder, &file), &taken);
                    keep(&folder.join(format!("{name}.gpg")), mine)?;
                }
            }
            (Some(one), None) | (None, Some(one)) => keep(&file, one)?,
            (None, None) => repository.stage(&file, false)?,
        }
        Ok(owners(&conflict.file)
            .next()
            .map_or(conflict.file.as_str(), |(entry, _)| entry))
    }
}

fn relative_name(folder: &Path, file: &Path) -> String {
    let inside = file.strip_prefix(folder).unwrap_or(file);
    inside.with_extension("").to_string_lossy().into_owned()
}

/// Every file of `folder`, which may not be there.
fn files_of(folder: &Path) -> io::Result<Vec<PathBuf>> {
    match files_in(folder) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        files => files,
    }
}

/// The encrypted files of `folder`, without what is hidden.
fn encrypted_files(folder: &Path) -> io::Result<Vec<PathBuf>> {
    let mut files = files_of(folder)?;
    files.retain(|file| {
        let is_hidden = file
            .strip_prefix(folder)
            .unwrap_or(file)
            .components()
            .any(|part| part.as_os_str().to_string_lossy().starts_with('.'));
        !is_hidden && file.extension().is_some_and(|ext| ext == "gpg")
    });
    Ok(files)
}
