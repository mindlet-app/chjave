//! Writing files so that a crash never leaves half of one.

use std::ffi::OsString;
use std::fs;
use std::io::Write;
use std::path::Path;

use crate::error::Result;

/// Writes `content` to `file` in one step: to a temporary file beside it
/// first, which then takes the final name. Someone reading `file` sees the
/// old content or the new one, never a part of it.
pub(crate) fn write_atomically(file: &Path, content: &[u8]) -> Result<()> {
    let mut name = file.file_name().map(OsString::from).unwrap_or_default();
    name.push(".tmp");
    let temporary = file.with_file_name(name);
    let written = (|| -> std::io::Result<()> {
        let mut handle = fs::File::create(&temporary)?;
        handle.write_all(content)?;
        handle.sync_all()?;
        fs::rename(&temporary, file)
    })();
    if written.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    Ok(written?)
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
}
