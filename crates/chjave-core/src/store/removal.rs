//! Deleting a folder with everything in it.

use std::fs;
use std::path::{Path, PathBuf};

use super::{Store, files_in};
use crate::error::{Error, Result};

impl Store {
    /// Deletes a folder: its entries, those of its subfolders, and the
    /// `.gpg-id` files that said who could read them. One commit. Returns
    /// the entries that were deleted, sorted.
    ///
    /// A file that is not part of a store stays, and its folder with it. If
    /// the change cannot be recorded, every file comes back.
    ///
    /// A shared folder is not deleted this way: others have it too. See
    /// [`Store::leave_space`].
    pub fn remove_folder(&self, folder: &str) -> Result<Vec<String>> {
        let folder = folder.trim_matches('/');
        let inside = format!("{folder}/");
        let holds_space = self
            .space_folders()?
            .iter()
            .any(|space| space == folder || space.starts_with(&inside));
        // "" is the whole store: never a folder to delete.
        if folder.is_empty() || holds_space {
            return Err(Error::InvalidName {
                path: folder.to_string(),
            });
        }
        let directory = self.folder_path(folder)?;
        if !directory.is_dir() {
            return Err(Error::EntryNotFound {
                path: folder.to_string(),
            });
        }
        let mut files = files_in(&directory)?;
        files.retain(|file| is_part_of_the_store(file));
        let mut removed: Vec<String> = files
            .iter()
            .filter(|file| file.extension().is_some_and(|ext| ext == "gpg"))
            .map(|file| self.relative(&file.with_extension("")))
            // The files of an entry go with it: they are not entries.
            .filter(|path| !self.is_attachment(path))
            .collect();
        self.delete(files, folder)?;
        removed.sort();
        Ok(removed)
    }

    /// Deletes `files`, all there is of `name` (an entry or a folder), in
    /// one change. If it cannot be recorded, every file comes back.
    pub(super) fn delete(&self, files: Vec<PathBuf>, name: &str) -> Result<()> {
        let files: Vec<(PathBuf, Vec<u8>)> = files
            .into_iter()
            .map(|file| {
                let content = fs::read(&file)?;
                Ok((file, content))
            })
            .collect::<Result<_>>()?;
        let put_back = || {
            for (file, content) in &files {
                if let Some(parent) = file.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                let _ = fs::write(file, content);
                // Git too forgets that they were to go, or the next change
                // would take them along.
                if let Ok(space) = self.space_of(name) {
                    let _ = space.repository.stage(file, true);
                }
            }
        };
        let deleted = files.iter().try_for_each(|(file, _)| {
            fs::remove_file(file)?;
            self.prune(file);
            Ok(())
        });
        let paths: Vec<&Path> = files.iter().map(|(file, _)| file.as_path()).collect();
        deleted
            .and_then(|()| self.record(&paths, |space| format!("Remove {}", space.inside(name))))
            .inspect_err(|_| put_back())
    }
}

/// An encrypted file, or the list of who can read a folder.
pub(super) fn is_part_of_the_store(file: &Path) -> bool {
    file.extension().is_some_and(|ext| ext == "gpg")
        || file.file_name().is_some_and(|name| name == ".gpg-id")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A store whose files hold no secret: nothing here decrypts.
    fn store(directory: &Path) -> Store {
        for file in ["clients/ovh", "clients/indigo/stripe", "perso/forum"] {
            let file = directory.join(format!("{file}.gpg"));
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, "x").unwrap();
        }
        fs::write(directory.join(".gpg-id"), "ME\n").unwrap();
        fs::write(directory.join("clients/.gpg-id"), "ME\nADA\n").unwrap();
        Store::open(directory).unwrap()
    }

    #[test]
    fn a_folder_goes_with_its_subfolders_and_its_list() {
        let directory = tempfile::tempdir().unwrap();
        let store = store(directory.path());
        assert_eq!(
            store.remove_folder("clients/").unwrap(),
            ["clients/indigo/stripe", "clients/ovh"]
        );
        assert!(!directory.path().join("clients").exists());
        assert!(store.contains("perso/forum"));
    }

    #[test]
    fn what_is_not_an_entry_stays() {
        let directory = tempfile::tempdir().unwrap();
        let store = store(directory.path());
        let note = directory.path().join("clients/readme.txt");
        fs::write(&note, "x").unwrap();
        store.remove_folder("clients").unwrap();
        assert!(note.exists());
        assert!(!store.contains("clients/ovh"));
    }

    #[test]
    fn neither_the_whole_store_nor_what_is_outside() {
        let directory = tempfile::tempdir().unwrap();
        let store = store(directory.path());
        for folder in ["", "/", "..", "clients/..", ".git", "nowhere"] {
            assert!(store.remove_folder(folder).is_err(), "{folder}");
        }
        assert_eq!(store.entries().unwrap().len(), 3);
    }

    #[test]
    fn everything_comes_back_when_the_change_cannot_be_recorded() {
        let directory = tempfile::tempdir().unwrap();
        let store = store(directory.path());
        // A `.git` that is not a repository: the commit fails.
        fs::create_dir(directory.path().join(".git")).unwrap();
        assert!(store.remove_folder("clients").is_err());
        assert_eq!(store.entries().unwrap().len(), 3);
        assert_eq!(
            fs::read_to_string(directory.path().join("clients/.gpg-id")).unwrap(),
            "ME\nADA\n"
        );
    }
}
