//! Files kept with an entry: a contract, a `.p8` key, recovery codes.
//!
//! The file `contract.pdf` of the entry `a/b` is encrypted, byte for byte,
//! in `a/b.files/contract.pdf.gpg`, for the people who read the entry.
//! `pass show a/b.files/contract.pdf > contract.pdf` gives it back.
//!
//! Such a file is not an entry: it is hidden from every list as long as its
//! entry is there. Here is what concerns the files themselves: their names,
//! how big they may be, how they come from the disk and go back to it. What
//! the store does with them is in `store/attachments.rs`.

use std::fs;
use std::io::{ErrorKind, Read, Write};
use std::path::Path;

use unicode_normalization::UnicodeNormalization;
use zeroize::Zeroizing;

use crate::error::{Error, Result};

/// The folder of the files of "a/b" is "a/b.files".
pub(crate) const SUFFIX: &str = ".files";

/// From this size on, an interface warns before adding a file: Git keeps
/// every version of it for ever, for everybody, even once it is deleted.
pub const WARN_FROM: u64 = 5_000_000;

/// Above this size a file is refused, for the same reason.
pub const LIMIT: u64 = 25_000_000;

/// The longest name, in bytes: file systems stop at 255, and ".gpg" comes
/// after it, then ".tmp" while an older Chjave writes it.
const LONGEST: usize = 247;

/// A file to add to an entry.
#[derive(Debug)]
pub struct NewFile {
    /// Its name with the entry. It is readable in the repository.
    pub name: String,
    pub content: Zeroizing<Vec<u8>>,
    /// The mark of a file that came from the internet, if it had one.
    pub quarantine: Option<Vec<u8>>,
    /// Takes the place of the file that has this name. Otherwise a taken
    /// name is an error: a person chooses.
    pub replace: bool,
}

impl NewFile {
    /// Reads `source`, to be kept under `name`. Refuses a file that is too
    /// big before reading it, and what is not a file.
    pub fn read(source: &Path, name: &str) -> Result<Self> {
        let file = fs::File::open(source)?;
        let metadata = file.metadata()?;
        if !metadata.is_file() {
            return Err(std::io::Error::new(ErrorKind::InvalidInput, "not a file").into());
        }
        check_size(metadata.len())?;
        // At once in its final size: growing would leave copies in memory.
        let mut content = Zeroizing::new(Vec::with_capacity(metadata.len() as usize + 1));
        // It may grow while it is read.
        file.take(LIMIT + 1).read_to_end(&mut content)?;
        check_size(content.len() as u64)?;
        Ok(Self {
            name: name.to_string(),
            content,
            quarantine: quarantine::read(source),
            replace: false,
        })
    }
}

pub(crate) fn check_size(size: u64) -> Result<()> {
    if size > LIMIT {
        return Err(Error::AttachmentTooBig { size });
    }
    Ok(())
}

// ----------------------------------------------------------------- names

/// `name` as it is kept, or an error if it is not a safe one: no way to
/// another folder, not hidden, nothing that shows as something else.
pub fn check_name(name: &str) -> Result<String> {
    let name = normal(name.trim());
    if name.is_empty() || suggest_name(&name) != name {
        return Err(Error::InvalidAttachmentName { name });
    }
    Ok(name)
}

/// The closest safe name, to propose: "2026-01 invoice.pdf" for
/// "2026/01 invoice.pdf".
pub fn suggest_name(name: &str) -> String {
    let name: String = normal(name)
        .chars()
        .filter(|&c| !is_deceptive(c))
        .map(|c| {
            if c == '/' || c == '\\' || c.is_control() {
                '-'
            } else {
                c
            }
        })
        .collect();
    let name = name
        .trim_start_matches(|c: char| c == '.' || c.is_whitespace())
        .trim_end();
    let (stem, extension) = split(name);
    let mut stem = stem.to_string();
    while !stem.is_empty() && stem.len() + extension.len() > LONGEST {
        stem.pop();
    }
    match format!("{}{extension}", stem.trim_end()) {
        name if name.is_empty() || name.len() > LONGEST => "file".to_string(),
        name => name,
    }
}

/// `name`, or the first of "name (2).pdf", "name (3).pdf"… that `taken`
/// does not hold.
pub fn free_name(name: &str, taken: &[String]) -> String {
    let is_free = |name: &str| taken_name(name, taken).is_none();
    let (stem, extension) = split(name);
    std::iter::once(name.to_string())
        .chain((2..).map(|number| {
            let end = format!(" ({number}){extension}");
            let mut stem = stem.to_string();
            while stem.len() + end.len() > LONGEST {
                stem.pop();
            }
            format!("{stem}{end}")
        }))
        .find(|name| is_free(name))
        .unwrap_or_default()
}

/// The one of `taken` that a disk may take for `name`.
pub fn taken_name<'a>(name: &str, taken: &'a [String]) -> Option<&'a String> {
    taken.iter().find(|other| same_name(other, name))
}

/// Two names a disk may take for one: a Mac does not tell "Contract.pdf"
/// from "contract.pdf".
pub(crate) fn same_name(a: &str, b: &str) -> bool {
    normal(a).to_lowercase() == normal(b).to_lowercase()
}

/// "é" as one letter: a Mac may write it as two, and the same name would
/// then be two names elsewhere.
pub(crate) fn normal(name: &str) -> String {
    name.nfc().collect()
}

/// Letters that change how the others show: "fdp.exe" could read "exe.pdf".
fn is_deceptive(c: char) -> bool {
    matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
}

/// "contract" and ".pdf".
fn split(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(at) if at > 0 => name.split_at(at),
        _ => (name, ""),
    }
}

/// The entries `path` could be a file of, with its name there: "a/b" and
/// "contract.pdf" for "a/b.files/contract.pdf". The outermost first.
pub(crate) fn owners(path: &str) -> impl Iterator<Item = (&str, &str)> {
    path.match_indices('/').filter_map(|(slash, _)| {
        let entry = path[..slash].strip_suffix(SUFFIX)?;
        let has_name = !entry.is_empty() && !entry.ends_with('/');
        has_name.then(|| (entry, &path[slash + 1..]))
    })
}

// ------------------------------------------------------------ on the disk

/// Writes `content` in clear to `destination`, readable by its owner only.
/// Unless `overwrite`, fails when something is already there.
pub(crate) fn write_out(
    destination: &Path,
    content: &[u8],
    quarantine: Option<&[u8]>,
    overwrite: bool,
) -> Result<()> {
    if !overwrite {
        return write_new(destination, content, quarantine);
    }
    // Beside it first: what is there stays whole until the new one is.
    let mut name = std::ffi::OsString::from(".");
    name.push(destination.file_name().unwrap_or_default());
    name.push(format!(".chjave-{}", std::process::id()));
    let temporary = destination.with_file_name(name);
    write_new(&temporary, content, quarantine)?;
    fs::rename(&temporary, destination).inspect_err(|_| {
        let _ = fs::remove_file(&temporary);
    })?;
    Ok(())
}

fn write_new(file: &Path, content: &[u8], quarantine: Option<&[u8]>) -> Result<()> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut handle = options.open(file)?;
    let written = (|| {
        // Marked before it holds anything.
        if let Some(mark) = quarantine {
            quarantine::write(file, mark)?;
        }
        handle.write_all(content)?;
        handle.sync_all()
    })();
    if written.is_err() {
        let _ = fs::remove_file(file);
    }
    Ok(written?)
}

/// What macOS notes on a file that came from the internet, to warn before
/// it is opened. The encrypted file carries it on this Mac, so that the
/// file that comes out of it has it too. Git does not keep it.
pub(crate) mod quarantine {
    use std::path::Path;

    #[cfg(target_os = "macos")]
    pub use super::mac_quarantine::{read, write};
    #[cfg(not(target_os = "macos"))]
    pub use super::no_quarantine::{read, write};

    /// Marks `to` again, after it was written again. Only this Mac would
    /// miss the mark: never an error.
    pub fn keep(mark: Option<Vec<u8>>, to: &Path) {
        if let Some(mark) = mark {
            let _ = write(to, &mark);
        }
    }
}

#[cfg(target_os = "macos")]
mod mac_quarantine {
    use std::ffi::{CStr, CString};
    use std::io;
    use std::os::unix::ffi::OsStrExt;
    use std::path::Path;

    const NAME: &CStr = c"com.apple.quarantine";

    pub fn read(file: &Path) -> Option<Vec<u8>> {
        let file = CString::new(file.as_os_str().as_bytes()).ok()?;
        // The mark is a short line of text.
        let mut mark = vec![0u8; 1024];
        // SAFETY: both names end with a NUL, and `mark` is as long as said.
        let length = unsafe {
            libc::getxattr(
                file.as_ptr(),
                NAME.as_ptr(),
                mark.as_mut_ptr().cast(),
                mark.len(),
                0,
                0,
            )
        };
        mark.truncate(usize::try_from(length).ok()?);
        Some(mark)
    }

    pub fn write(file: &Path, mark: &[u8]) -> io::Result<()> {
        let file = CString::new(file.as_os_str().as_bytes())?;
        // SAFETY: as above.
        let done = unsafe {
            libc::setxattr(
                file.as_ptr(),
                NAME.as_ptr(),
                mark.as_ptr().cast(),
                mark.len(),
                0,
                0,
            )
        };
        if done == 0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod no_quarantine {
    use std::io;
    use std::path::Path;

    pub fn read(_: &Path) -> Option<Vec<u8>> {
        None
    }

    pub fn write(_: &Path, _: &[u8]) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_safe_or_refused() {
        for name in [
            "contrat.pdf",
            "Contrat signé (v2).pdf",
            "facture [2]*.pdf",
            "2026:01.pdf",
            "AuthKey_ABC123.p8",
            "a \"b\".txt",
            "LICENSE",
        ] {
            assert_eq!(check_name(name).unwrap(), name);
        }
        for name in [
            "",
            "  ",
            ".",
            "..",
            ".env",
            "../x",
            "a/b",
            "a\\b",
            "a\0b",
            "a\nb",
            "contract\u{202e}fdp.exe",
        ] {
            assert!(
                matches!(check_name(name), Err(Error::InvalidAttachmentName { .. })),
                "{name:?}"
            );
        }
        assert!(check_name(&"é".repeat(124)).is_err());
        // One name for two ways of writing it.
        assert_eq!(
            check_name("re\u{301}sume\u{301}.pdf").unwrap(),
            "résumé.pdf"
        );
        assert_eq!(check_name(" a.pdf ").unwrap(), "a.pdf");
    }

    #[test]
    fn proposes_a_safe_name() {
        for (name, expected) in [
            ("2026/01 facture.pdf", "2026-01 facture.pdf"),
            (".env", "env"),
            ("..", "file"),
            ("../../etc/passwd", "-..-etc-passwd"),
            ("a\nb.txt", "a-b.txt"),
            ("contract\u{202e}fdp.exe", "contractfdp.exe"),
        ] {
            assert_eq!(suggest_name(name), expected, "{name:?}");
            check_name(&suggest_name(name)).unwrap();
        }
        let long = suggest_name(&format!("{}.pdf", "é".repeat(300)));
        assert!(long.len() <= LONGEST && long.ends_with("é.pdf"));
        check_name(&long).unwrap();
        check_name(&suggest_name(&format!("a.{}", "x".repeat(300)))).unwrap();
    }

    #[test]
    fn finds_a_free_name() {
        let taken = ["Contrat.pdf", "contrat (2).pdf", "notes"].map(str::to_string);
        assert_eq!(free_name("contrat.pdf", &taken), "contrat (3).pdf");
        assert_eq!(free_name("notes", &taken), "notes (2)");
        assert_eq!(free_name("autre.pdf", &taken), "autre.pdf");
    }

    #[test]
    fn knows_whose_file_a_path_may_be() {
        let found = |path| owners(path).collect::<Vec<_>>();
        assert_eq!(found("a/b.files/x.pdf"), [("a/b", "x.pdf")]);
        assert_eq!(
            found("a.files/b.files/x"),
            [("a", "b.files/x"), ("a.files/b", "x")]
        );
        assert!(found("a/b.files").is_empty());
        assert!(found("a/.files/x").is_empty());
        assert!(found("a/b/x").is_empty());
    }

    #[test]
    fn what_goes_out_is_private_and_never_lands_on_something() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("key.p8");
        write_out(&file, b"\0one", None, false).unwrap();
        assert!(write_out(&file, b"two", None, false).is_err());
        assert_eq!(fs::read(&file).unwrap(), b"\0one");
        write_out(&file, b"two", None, true).unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"two");
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&file).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
    }

    #[test]
    fn reads_a_file_and_refuses_the_rest() {
        let folder = tempfile::tempdir().unwrap();
        assert!(NewFile::read(folder.path(), "x").is_err());
        let big = folder.path().join("big");
        fs::File::create(&big).unwrap().set_len(LIMIT + 1).unwrap();
        assert!(matches!(
            NewFile::read(&big, "big"),
            Err(Error::AttachmentTooBig { size }) if size == LIMIT + 1
        ));
        let small = folder.path().join("small");
        fs::write(&small, b"\xff\0\r\n").unwrap();
        assert_eq!(*NewFile::read(&small, "x").unwrap().content, b"\xff\0\r\n");
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn the_mark_of_the_internet_follows_the_file() {
        let folder = tempfile::tempdir().unwrap();
        let source = folder.path().join("setup.pkg");
        fs::write(&source, "x").unwrap();
        assert_eq!(quarantine::read(&source), None);
        quarantine::write(&source, b"0081;0;Safari;").unwrap();
        let read = NewFile::read(&source, "setup.pkg").unwrap();
        let out = folder.path().join("out.pkg");
        write_out(&out, &read.content, read.quarantine.as_deref(), false).unwrap();
        // macOS may add to it: the start is ours.
        assert!(quarantine::read(&out).unwrap().starts_with(b"0081;"));
    }
}
