//! The files kept with an entry. See `chjave_core::attachment`.

use std::path::Path;

use chjave_core::attachment::{self, NewFile};

use crate::{Result, Vault};

/// A file kept with an entry. Nothing was decrypted to know this.
#[derive(uniffi::Record)]
pub struct EntryFile {
    pub name: String,
    /// The size of the encrypted file: a little more than its own.
    pub size: u64,
    /// Who added it, or last replaced it, and when (Unix time). Unknown
    /// (nil) when the store has no history.
    pub author: Option<String>,
    pub date: Option<u64>,
}

/// A file of this machine to keep with an entry.
#[derive(uniffi::Record)]
pub struct FileToAdd {
    /// Where it is.
    pub source: String,
    /// The name it gets, readable in the repository.
    pub name: String,
    /// Takes the place of the file that has this name.
    pub replace: bool,
}

/// How big a file may be, in bytes. Git keeps every file for ever.
#[derive(uniffi::Record)]
pub struct FileLimits {
    pub warn_from: u64,
    pub limit: u64,
}

#[uniffi::export]
impl Vault {
    /// The files of an entry, by name.
    pub fn files(&self, path: String) -> Result<Vec<EntryFile>> {
        let files = self.store.attachments(&path)?;
        Ok(files
            .into_iter()
            .map(|file| {
                let change = self.store.attachment_change(&path, &file.name);
                let change = change.ok().flatten();
                EntryFile {
                    name: file.name,
                    size: file.size,
                    date: change.as_ref().map(|change| change.date),
                    author: change.map(|change| change.author),
                }
            })
            .collect())
    }

    /// Encrypts files and keeps them with an entry. If one cannot be, none
    /// is.
    pub fn add_files(&self, path: String, files: Vec<FileToAdd>) -> Result<()> {
        let files: Vec<NewFile> = files
            .into_iter()
            .map(|file| {
                let mut new = NewFile::read(Path::new(&file.source), &file.name)?;
                new.replace = file.replace;
                Ok(new)
            })
            .collect::<Result<_>>()?;
        Ok(self.store.attach(&path, &files)?)
    }

    /// Writes a file in clear to `destination`, for its owner only.
    pub fn save_file(
        &self,
        path: String,
        name: String,
        destination: String,
        overwrite: bool,
    ) -> Result<()> {
        let destination = Path::new(&destination);
        Ok(self
            .store
            .save_attachment(&path, &name, destination, overwrite)?)
    }

    pub fn rename_file(&self, path: String, from: String, to: String) -> Result<()> {
        Ok(self.store.rename_attachment(&path, &from, &to)?)
    }

    /// Deletes a file of an entry. The history keeps it.
    pub fn remove_file(&self, path: String, name: String) -> Result<()> {
        Ok(self.store.detach(&path, &name)?)
    }

    /// Brings back a file that was deleted from an entry, as it was just
    /// before.
    pub fn undelete_file(&self, path: String, name: String) -> Result<()> {
        Ok(self.store.undelete_attachment(&path, &name)?)
    }
}

#[uniffi::export]
pub fn file_limits() -> FileLimits {
    FileLimits {
        warn_from: attachment::WARN_FROM,
        limit: attachment::LIMIT,
    }
}

/// True for a name a file can be kept under.
#[uniffi::export]
pub fn is_file_name(name: String) -> bool {
    attachment::check_name(&name).is_ok()
}

/// The closest name a file can be kept under.
#[uniffi::export]
pub fn suggested_file_name(name: String) -> String {
    attachment::suggest_name(&name)
}

/// The one of `taken` a Mac would not tell from `name`, whatever its case.
#[uniffi::export]
pub fn taken_file_name(name: String, taken: Vec<String>) -> Option<String> {
    attachment::taken_name(&name, &taken).cloned()
}

/// `name`, or "name (2).pdf" when `taken` holds it.
#[uniffi::export]
pub fn free_file_name(name: String, taken: Vec<String>) -> String {
    attachment::free_name(&name, &taken)
}
