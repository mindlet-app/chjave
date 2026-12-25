//! Writing files so that a crash never leaves half of one, and a change that
//! fails never loses what was there.

use std::fs;
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::attachment::quarantine;
use crate::error::Result;

/// Writes `content` to `file` in one step: to a temporary file beside it
/// first, which then takes the final name. Someone reading `file` sees the
/// old content or the new one, never a part of it. If anything fails, the
/// old content is still there, whole.
pub(crate) fn write_atomically(file: &Path, content: &[u8]) -> Result<()> {
    let temporary = file.with_file_name(temporary_name());
    let written = (|| -> io::Result<()> {
        let mut handle = fs::File::create(&temporary)?;
        // It takes the place of a file: whoever could read that one still can.
        if let Ok(replaced) = fs::metadata(file) {
            handle.set_permissions(replaced.permissions())?;
        }
        handle.write_all(content)?;
        handle.sync_all()?;
        fs::rename(&temporary, file)
    })();
    if written.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    Ok(written?)
}

/// A name nobody else writes to: the app, a terminal and the program of a
/// browser may replace the same file at once. Hidden, so that no list shows
/// one a crash left, and short, whatever the name of the file.
fn temporary_name() -> String {
    static WRITTEN: AtomicU64 = AtomicU64::new(0);
    let number = WRITTEN.fetch_add(1, Ordering::Relaxed);
    format!(".chjave-{}-{number}.tmp", process::id())
}

/// A file as it was before a change, to give it back if the change fails.
#[derive(Debug)]
pub(crate) struct Before {
    file: PathBuf,
    /// None when there was no such file.
    content: Option<Vec<u8>>,
    /// The mark of a file that came from the internet.
    mark: Option<Vec<u8>>,
}

impl Before {
    pub(crate) fn of(file: &Path) -> Result<Self> {
        let content = match fs::read(file) {
            Ok(content) => Some(content),
            Err(error) if error.kind() == ErrorKind::NotFound => None,
            Err(error) => return Err(error.into()),
        };
        Ok(Self {
            file: file.to_path_buf(),
            content,
            mark: quarantine::read(file),
        })
    }

    pub(crate) fn file(&self) -> &Path {
        &self.file
    }

    /// Makes the file what it was, its folder too if it went with it. On an
    /// error, a full disk for one, whatever holds its content now must stay.
    pub(crate) fn put_back(&self) -> Result<()> {
        let Some(content) = &self.content else {
            return match fs::remove_file(&self.file) {
                Err(error) if error.kind() != ErrorKind::NotFound => Err(error.into()),
                _ => Ok(()),
            };
        };
        if fs::read(&self.file).is_ok_and(|there| there == *content) {
            return Ok(());
        }
        if let Some(folder) = self.file.parent() {
            fs::create_dir_all(folder)?;
        }
        write_atomically(&self.file, content)?;
        quarantine::keep(self.mark.clone(), &self.file);
        Ok(())
    }
}

/// Gives back every file that can be. One that cannot does not keep the
/// others from it.
pub(crate) fn put_back(files: &[Before]) {
    for file in files {
        let _ = file.put_back();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_a_file_and_leaves_nothing_beside_it() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("github.gpg");
        fs::write(&file, b"old").unwrap();
        write_atomically(&file, b"new").unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"new");
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
    }

    #[test]
    fn a_name_may_be_as_long_as_the_disk_allows() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("a".repeat(255));
        write_atomically(&file, b"x").unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"x");
    }

    #[test]
    fn two_writers_do_not_share_their_temporary_file() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("list");
        // Long enough for one to be in the middle when the other starts.
        let contents = [b"a", b"b"].map(|letter| letter.repeat(200_000));
        std::thread::scope(|scope| {
            for content in &contents {
                scope.spawn(|| {
                    for _ in 0..10 {
                        write_atomically(&file, content).unwrap();
                    }
                });
            }
        });
        let written = fs::read(&file).unwrap();
        assert!(contents.contains(&written));
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn a_file_kept_from_others_stays_so() {
        use std::os::unix::fs::PermissionsExt;

        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("github.gpg");
        fs::write(&file, b"old").unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
        write_atomically(&file, b"new").unwrap();
        let mode = fs::metadata(&file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn a_file_comes_back_with_its_folder_and_a_new_one_goes() {
        let folder = tempfile::tempdir().unwrap();
        let old = folder.path().join("clients/ovh.gpg");
        let new = folder.path().join("clients.gpg");
        fs::create_dir(folder.path().join("clients")).unwrap();
        fs::write(&old, b"old").unwrap();
        let before = [Before::of(&old).unwrap(), Before::of(&new).unwrap()];
        fs::remove_dir_all(folder.path().join("clients")).unwrap();
        fs::write(&new, b"new").unwrap();
        put_back(&before);
        assert_eq!(fs::read(&old).unwrap(), b"old");
        assert!(!new.exists());
    }
}
