//! Moving files of the store together: all of them, or none.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use zeroize::Zeroizing;

use super::Store;
use crate::attachment::quarantine;
use crate::error::{Error, Result};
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
        let originals: Vec<Option<Vec<u8>>> = moves
            .iter()
            .map(|step| {
                step.again
                    .as_ref()
                    .map(|_| fs::read(&step.before))
                    .transpose()
            })
            .collect::<io::Result<_>>()?;
        let undo = |done: usize| {
            for (step, original) in moves[..done].iter().zip(&originals).rev() {
                if let Some(folder) = step.before.parent() {
                    let _ = fs::create_dir_all(folder);
                }
                match original {
                    Some(original) => {
                        let _ = fs::write(&step.before, original);
                        let _ = fs::remove_file(&step.after);
                    }
                    None => {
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
                        fs::remove_file(&step.before)?;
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
