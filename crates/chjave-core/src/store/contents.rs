//! What a store holds, read in one walk of its folders.
//!
//! The names say it all: nothing is opened, nothing is decrypted. Hidden
//! names are not part of a store, and the files kept with an entry are not
//! entries (see `crate::attachment`).

use std::fs::{self, DirEntry};
use std::io;
use std::path::Path;

use super::attachments::holds_files_of_an_entry;
use crate::space::full_name;

/// Each list is sorted.
#[derive(Debug, Default)]
pub(crate) struct Contents {
    /// Every entry: "mindlet/github".
    pub entries: Vec<String>,
    /// The folders with a list of readers of their own, "" for the root.
    pub lists: Vec<String>,
    /// The folders with a repository of their own, the root left out. `pass`
    /// goes to the innermost repository; one level of sharing is what a
    /// person can follow: what is inside a space is that space.
    pub spaces: Vec<String>,
}

impl Contents {
    pub fn read(root: &Path) -> io::Result<Self> {
        let mut found = Self::default();
        // Each with its name, and whether it is in a space.
        let mut folders = vec![(root.to_path_buf(), String::new(), false)];
        while let Some((path, folder, mut is_in_space)) = folders.pop() {
            let mut inside = Vec::new();
            for item in fs::read_dir(&path)? {
                let item = item?;
                let name = item.file_name().to_string_lossy().into_owned();
                if name == ".gpg-id" {
                    found.lists.push(folder.clone());
                } else if name == ".git" && !folder.is_empty() && !is_in_space {
                    found.spaces.push(folder.clone());
                    is_in_space = true;
                } else if name.starts_with('.') {
                    continue;
                } else if is_folder(&item) {
                    if !holds_files_of_an_entry(&item.path()) {
                        inside.push((item.path(), full_name(&folder, &name)));
                    }
                } else if let Some(entry) = name.strip_suffix(".gpg") {
                    found.entries.push(full_name(&folder, entry));
                }
            }
            folders.extend(
                inside
                    .into_iter()
                    .map(|(path, folder)| (path, folder, is_in_space)),
            );
        }
        found.entries.sort();
        found.lists.sort();
        found.spaces.sort();
        Ok(found)
    }
}

/// True for a folder, or for a link to one. The listing says which: only a
/// link is worth another question to the disk.
pub(super) fn is_folder(item: &DirEntry) -> bool {
    match item.file_type() {
        Ok(kind) if kind.is_symlink() => item.path().is_dir(),
        Ok(kind) => kind.is_dir(),
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_walk_finds_the_entries_the_lists_and_the_spaces() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path();
        for folder in [
            ".git",
            "mindlet",
            "acme/.git",
            "acme/clients/.git",
            "acme/.public-keys",
            // The files of an entry, and a space that only looks like them.
            "mindlet/ovh.files",
            "team.files/.git",
        ] {
            fs::create_dir_all(root.join(folder)).unwrap();
        }
        for file in [
            ".gpg-id",
            ".git/config.gpg",
            "notes.txt",
            "qonto.gpg",
            "mindlet/ovh.gpg",
            "mindlet/ovh.files/contract.pdf.gpg",
            "acme/.gpg-id",
            "acme/.public-keys/ABCD.gpg",
            "acme/clients/v1.2.gpg",
            "team.gpg",
            "team.files/shop.gpg",
        ] {
            fs::write(root.join(file), "").unwrap();
        }
        let contents = Contents::read(root).unwrap();
        assert_eq!(
            contents.entries,
            [
                "acme/clients/v1.2",
                "mindlet/ovh",
                "qonto",
                "team",
                "team.files/shop"
            ]
        );
        assert_eq!(contents.lists, ["", "acme"]);
        assert_eq!(contents.spaces, ["acme", "team.files"]);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_is_followed() {
        use std::os::unix::fs::symlink;

        let directory = tempfile::tempdir().unwrap();
        let (root, elsewhere) = (directory.path().join("s"), directory.path().join("e"));
        fs::create_dir(&root).unwrap();
        fs::create_dir(&elsewhere).unwrap();
        fs::write(elsewhere.join("shop.gpg"), "").unwrap();
        symlink(&elsewhere, root.join("linked")).unwrap();
        symlink(elsewhere.join("shop.gpg"), root.join("same.gpg")).unwrap();
        symlink(directory.path().join("gone"), root.join("gone")).unwrap();
        assert_eq!(
            Contents::read(&root).unwrap().entries,
            ["linked/shop", "same"]
        );
    }
}
