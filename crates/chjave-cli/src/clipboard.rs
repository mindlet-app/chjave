//! The clipboard, for secrets.
//!
//! Copying a password is the main gesture of Chjave, and the clipboard is
//! where a password is most exposed: every app can read it, and clipboard
//! managers keep a history. So a copy made here has two properties:
//!
//! 1. It is marked as a secret. On a Mac that is the pasteboard type
//!    `org.nspasteboard.ConcealedType`, a convention clipboard managers
//!    follow (nspasteboard.org): they do not record it.
//! 2. It is cleared after 45 seconds, but only if the clipboard still holds
//!    what we put there. If the person copied something else meanwhile, we
//!    leave it alone.
//!
//! The command returns at once. The clearing is done by a second copy of
//! this program, started in the background and left on its own, the same
//! way `pass -c` does it. That second process is never given the secret:
//! it receives a SHA-256 fingerprint of it on its standard input (never in
//! its arguments, which every user of the machine can list), and compares
//! fingerprints when the time comes.
//!
//! Why the `arboard` crate: it is the maintained, cross-platform clipboard
//! crate (by 1Password), it writes to `NSPasteboard` through `objc2`, and
//! it already implements the concealed type as `exclude_from_history()`.
//! Writing the same three Objective-C calls by hand with `objc2-app-kit`
//! would add `unsafe` code here for no gain. It is built without its
//! image support, which Chjave does not need.
//!
//! The [`Clipboard`] trait is the seam for another system: implement it,
//! return it from `system()`, and nothing else changes.

use std::env;
use std::fmt;
use std::fs;
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use sha2::{Digest, Sha256};

/// What Chjave needs from a clipboard.
pub trait Clipboard {
    /// Replaces the content of the clipboard with `text`, marked as a
    /// secret so that clipboard managers skip it.
    fn put_secret(&mut self, text: &str) -> Result<(), ClipboardError>;
    /// The text in the clipboard now, if it holds text.
    fn text(&mut self) -> Option<String>;
    /// Empties the clipboard.
    fn clear(&mut self) -> Result<(), ClipboardError>;
}

/// The clipboard could not be used. The text comes from the system and is
/// shown greyed, after our own sentence.
#[derive(Debug)]
pub struct ClipboardError(pub String);

impl fmt::Display for ClipboardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// After how long a copy is cleared, unless `CHJAVE_CLIP_TIME` says
/// otherwise (in seconds, like `PASSWORD_STORE_CLIP_TIME` for `pass`).
const DEFAULT_SECONDS: u64 = 45;

/// The hidden argument that turns this program into the background
/// process that clears the clipboard.
pub const FORGET_COMMAND: &str = "__forget-clipboard";

/// Copies a secret, and arranges for it to be cleared. Returns the number
/// of seconds it will stay.
pub fn copy_secret(text: &str) -> Result<u64, ClipboardError> {
    let mut clipboard = open()?;
    clipboard.put_secret(text)?;
    let seconds = clear_delay();
    if let Err(error) = start_forgetting(text, seconds) {
        // A secret that nothing will clear must not stay there.
        let _ = clipboard.clear();
        return Err(ClipboardError(error.to_string()));
    }
    Ok(seconds)
}

/// True if this system has a clipboard Chjave knows how to use.
pub fn is_supported() -> bool {
    open().is_ok()
}

/// How long a copy stays in the clipboard, in seconds.
pub fn clear_delay() -> u64 {
    env::var("CHJAVE_CLIP_TIME")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(DEFAULT_SECONDS)
}

/// The clipboard to use: the system's, or a plain file when
/// `CHJAVE_CLIPBOARD_FILE` names one. The file exists for the tests, which
/// must not touch the clipboard of the person running them.
fn open() -> Result<Box<dyn Clipboard>, ClipboardError> {
    match env::var_os("CHJAVE_CLIPBOARD_FILE") {
        Some(file) => Ok(Box::new(FileClipboard(file.into()))),
        None => system(),
    }
}

/// Starts the background process that will clear the clipboard.
fn start_forgetting(text: &str, seconds: u64) -> io::Result<()> {
    let mut command = Command::new(env::current_exe()?);
    command
        .arg(FORGET_COMMAND)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // Its own process group: ctrl-c in the terminal does not reach it.
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);

    let mut child = command.spawn()?;
    if let Some(mut stdin) = child.stdin.take() {
        writeln!(stdin, "{seconds}\n{}", fingerprint(text))?;
    }
    // The child is not waited for: it outlives this process.
    Ok(())
}

/// What the background process does: wait, then clear the clipboard if it
/// still holds what was copied.
pub fn forget_later() -> io::Result<()> {
    let mut order = String::new();
    io::stdin().read_to_string(&mut order)?;
    let mut lines = order.lines();
    let seconds: u64 = lines
        .next()
        .and_then(|line| line.parse().ok())
        .unwrap_or(DEFAULT_SECONDS);
    let expected = lines.next().unwrap_or_default();

    thread::sleep(Duration::from_secs(seconds));

    if let Ok(mut clipboard) = open()
        && clipboard
            .text()
            .is_some_and(|text| fingerprint(&text) == expected)
    {
        clipboard
            .clear()
            .map_err(|error| io::Error::other(error.to_string()))?;
    }
    Ok(())
}

/// A SHA-256 of the text, in hexadecimal: enough to recognise it later
/// without keeping it.
fn fingerprint(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[cfg(target_os = "macos")]
fn system() -> Result<Box<dyn Clipboard>, ClipboardError> {
    arboard::Clipboard::new()
        .map(|clipboard| Box::new(MacClipboard(clipboard)) as Box<dyn Clipboard>)
        .map_err(|error| ClipboardError(error.to_string()))
}

#[cfg(not(target_os = "macos"))]
fn system() -> Result<Box<dyn Clipboard>, ClipboardError> {
    Err(ClipboardError(
        "the clipboard of this system is not supported yet".to_string(),
    ))
}

/// The general pasteboard of macOS.
#[cfg(target_os = "macos")]
struct MacClipboard(arboard::Clipboard);

#[cfg(target_os = "macos")]
impl Clipboard for MacClipboard {
    fn put_secret(&mut self, text: &str) -> Result<(), ClipboardError> {
        use arboard::SetExtApple;
        self.0
            .set()
            .exclude_from_history()
            .text(text)
            .map_err(|error| ClipboardError(error.to_string()))
    }

    fn text(&mut self) -> Option<String> {
        self.0.get_text().ok()
    }

    fn clear(&mut self) -> Result<(), ClipboardError> {
        self.0
            .clear()
            .map_err(|error| ClipboardError(error.to_string()))
    }
}

/// A file that plays the clipboard, for the tests.
struct FileClipboard(PathBuf);

impl Clipboard for FileClipboard {
    fn put_secret(&mut self, text: &str) -> Result<(), ClipboardError> {
        fs::write(&self.0, text).map_err(|error| ClipboardError(error.to_string()))
    }

    fn text(&mut self) -> Option<String> {
        fs::read_to_string(&self.0)
            .ok()
            .filter(|text| !text.is_empty())
    }

    fn clear(&mut self) -> Result<(), ClipboardError> {
        fs::write(&self.0, "").map_err(|error| ClipboardError(error.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fingerprint_recognises_the_text_without_holding_it() {
        let print = fingerprint("hunter2");
        assert_eq!(print.len(), 64);
        assert_eq!(print, fingerprint("hunter2"));
        assert_ne!(print, fingerprint("hunter3"));
        assert!(!print.contains("hunter2"));
    }

    #[test]
    fn the_file_clipboard_holds_then_forgets() {
        let folder = tempfile::tempdir().unwrap();
        let mut clipboard = FileClipboard(folder.path().join("clipboard"));
        assert_eq!(clipboard.text(), None);
        clipboard.put_secret("hunter2").unwrap();
        assert_eq!(clipboard.text().as_deref(), Some("hunter2"));
        clipboard.clear().unwrap();
        assert_eq!(clipboard.text(), None);
    }
}
