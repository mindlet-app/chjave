//! Moving files of the store together: all of them, or none.

use std::fs;
use std::path::{Path, PathBuf};

use zeroize::Zeroizing;

use super::Store;
use crate::attachment::quarantine;
use crate::error::{Error, Result};
use crate::files::Before;
use crate::space::Space;

/// A file on its way to another place.
pub(super) struct Move {
    before: PathBuf,
    after: PathBuf,
    /// Its content and its new readers, when these are not the same as
    /// before: it is encrypted again.
    again: Option<(Zeroizing<Vec<u8>>, Vec<String>)>,
    /// Part of the store: its move goes into the history.
    is_kept: bool,
}

impl Store {
    /// Prepares the move of `before` to `after`, a free place: a file that
    /// needs it is decrypted now, before anything moves. `source` is what
    /// moves as a whole: a `.gpg-id` in there goes along, and decides for
    /// the same readers.
    pub(super) fn plan_move(
        &self,
        before: PathBuf,
        after: PathBuf,
        source: Option<&Path>,
    ) -> Result<Move> {
        let is_encrypted = before.extension().is_some_and(|ext| ext == "gpg");
        let is_list = before.file_name().is_some_and(|name| name == ".gpg-id");
        let mut again = None;
        if is_encrypted {
            let parent = before.parent().unwrap_or(&self.root);
            let (decided_by, mut old) = self.nearest_ids(parent).ok_or(Error::NoRecipients)?;
            if source.is_none_or(|source| !decided_by.starts_with(source)) {
                let mut new = self.recipients_of(&after)?;
                old.sort();
                new.sort();
                if old != new {
                    again = Some((self.decrypt_file(&before)?, new));
                }
            }
        }
        Ok(Move {
            before,
            after,
            again,
            is_kept: is_encrypted || is_list,
        })
    }

    /// Moves everything, in one change. If one move fails, or the change
    /// cannot be recorded, every file goes back.
    pub(super) fn carry_out(
        &self,
        moves: &[Move],
        message: impl Fn(&Space) -> String,
    ) -> Result<()> {
        let originals: Vec<Option<Before>> = moves
            .iter()
            .map(|step| {
                step.again
                    .as_ref()
                    .map(|_| Before::of(&step.before))
                    .transpose()
            })
            .collect::<Result<_>>()?;
        let undo = |done: usize| {
            for (step, original) in moves[..done].iter().zip(&originals).rev() {
                match original {
                    // The only copy there is, until the first one is back.
                    Some(original) => {
                        if original.put_back().is_ok() {
                            let _ = fs::remove_file(&step.after);
                        }
                    }
                    None => {
                        if let Some(folder) = step.before.parent() {
                            let _ = fs::create_dir_all(folder);
                        }
                        let _ = fs::rename(&step.after, &step.before);
                    }
                }
                self.prune(&step.after);
            }
        };
        for (index, step) in moves.iter().enumerate() {
            let moved = (|| {
                if let Some(folder) = step.after.parent() {
                    fs::create_dir_all(folder)?;
                }
                match &step.again {
                    Some((plaintext, recipients)) => {
                        self.encrypt_to(&step.after, plaintext, recipients)?;
                        quarantine::keep(quarantine::read(&step.before), &step.after);
                        if let Err(error) = fs::remove_file(&step.before) {
                            // Still where it was, whole: the copy goes.
                            let _ = fs::remove_file(&step.after);
                            return Err(error.into());
                        }
                    }
                    None => fs::rename(&step.before, &step.after)?,
                }
                Ok(())
            })();
            if let Err(error) = moved {
                undo(index);
                self.prune(&step.after);
                return Err(error);
            }
        }
        for step in moves {
            self.prune(&step.before);
        }
        let paths: Vec<&Path> = moves
            .iter()
            .filter(|step| step.is_kept)
            .flat_map(|step| [step.before.as_path(), step.after.as_path()])
            .collect();
        self.record(&paths, message)
            .inspect_err(|_| undo(moves.len()))
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;
    use crate::crypto::rehearsal;

    /// Moves "clients/indigo" and "clients/vela", for other readers, and
    /// stops at the second one after `on_stop`. Gives back the folder.
    fn move_that_stops(on_stop: fn(&Path)) -> tempfile::TempDir {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().to_path_buf();
        for folder in ["clients", "archive"] {
            fs::create_dir(root.join(folder)).unwrap();
        }
        fs::write(root.join(".gpg-id"), "ME\n").unwrap();
        fs::write(root.join("archive/.gpg-id"), "ME\nADA\n").unwrap();
        for name in ["indigo", "vela"] {
            fs::write(root.join(format!("clients/{name}.gpg")), "for ME: x").unwrap();
        }
        let place = root.clone();
        let backend = rehearsal::stopping_after(1, move || on_stop(&place));
        let store = Store::open_with(&root, backend).unwrap();
        let moves: Vec<Move> = ["indigo", "vela"]
            .map(|name| {
                let at = |folder: &str| root.join(format!("{folder}/{name}.gpg"));
                store.plan_move(at("clients"), at("archive"), None).unwrap()
            })
            .into();
        assert!(store.carry_out(&moves, |_| String::new()).is_err());
        directory
    }

    #[test]
    fn a_move_that_stops_halfway_gives_every_file_back() {
        let directory = move_that_stops(|_| {});
        for name in ["indigo", "vela"] {
            let file = directory.path().join(format!("clients/{name}.gpg"));
            assert_eq!(fs::read_to_string(file).unwrap(), "for ME: x");
            let file = directory.path().join(format!("archive/{name}.gpg"));
            assert!(!file.exists());
        }
    }

    #[test]
    fn a_file_that_cannot_go_back_stays_where_it_went() {
        // Nothing can be written there any more, like on a full disk.
        let directory = move_that_stops(|root| {
            fs::set_permissions(root.join("clients"), fs::Permissions::from_mode(0o555)).unwrap();
        });
        let root = directory.path();
        fs::set_permissions(root.join("clients"), fs::Permissions::from_mode(0o755)).unwrap();
        assert!(!root.join("clients/indigo.gpg").exists());
        assert_eq!(
            fs::read_to_string(root.join("archive/indigo.gpg")).unwrap(),
            "for ADA ME: x"
        );
    }
}
