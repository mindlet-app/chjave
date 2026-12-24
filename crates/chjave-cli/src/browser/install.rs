//! The file that lets a browser start `chjave`, one per browser.
//!
//! It is a few lines of JSON in the browser's own folder: a name, the
//! program to start, and the only extension allowed to ask for it. Chjave
//! writes that file and nothing else there, only when the person runs
//! `chjave browser install`, and never makes the folder of a browser that
//! is not on this Mac.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use clap::ValueEnum;
use serde::Serialize;
use serde_json::{Value, json};

use super::{EXTENSIONS, HOST_NAME, is_app_path, origin};

/// The browsers Chjave knows, all built on Chromium.
#[derive(ValueEnum, Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Browser {
    Chrome,
    Brave,
    Edge,
    Arc,
    Chromium,
}

impl Browser {
    pub const ALL: [Browser; 5] = [
        Browser::Chrome,
        Browser::Brave,
        Browser::Edge,
        Browser::Arc,
        Browser::Chromium,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Browser::Chrome => "Google Chrome",
            Browser::Brave => "Brave",
            Browser::Edge => "Microsoft Edge",
            Browser::Arc => "Arc",
            Browser::Chromium => "Chromium",
        }
    }

    /// The page that lists the extensions.
    pub fn extensions_page(self) -> &'static str {
        match self {
            Browser::Chrome | Browser::Chromium => "chrome://extensions",
            Browser::Brave => "brave://extensions",
            Browser::Edge => "edge://extensions",
            Browser::Arc => "arc://extensions",
        }
    }

    /// The folder of the person's profiles, in `~/Library/Application
    /// Support`. Chrome and Edge document theirs; the others follow the
    /// rule of Chromium, `NativeMessagingHosts` inside that folder.
    fn folder(self) -> &'static str {
        match self {
            Browser::Chrome => "Google/Chrome",
            Browser::Brave => "BraveSoftware/Brave-Browser",
            Browser::Edge => "Microsoft Edge",
            Browser::Arc => "Arc/User Data",
            Browser::Chromium => "Chromium",
        }
    }

    /// Where the file goes.
    pub fn file(self, support: &Path) -> PathBuf {
        support
            .join(self.folder())
            .join("NativeMessagingHosts")
            .join(format!("{HOST_NAME}.json"))
    }

    /// Whether the browser was ever opened on this Mac.
    pub fn is_here(self, support: &Path) -> bool {
        support.join(self.folder()).is_dir()
    }
}

/// How things stand for one browser.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    /// The browser is not on this Mac.
    Absent,
    /// The browser is here, and does not know Chjave.
    Off,
    /// The browser can start this program.
    On { program: PathBuf },
    /// The file is there, but the browser could not use it: the program it
    /// names is gone, or the file is not the one this version writes.
    Broken { program: Option<PathBuf> },
}

/// Reads how things stand, and writes nothing.
pub fn state(browser: Browser, support: &Path) -> State {
    if !browser.is_here(support) {
        return State::Absent;
    }
    let text = match fs::read(browser.file(support)) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return State::Off,
        Err(_) => return State::Broken { program: None },
    };
    let written: Value = serde_json::from_slice(&text).unwrap_or_default();
    let Some(program) = written["path"].as_str().map(PathBuf::from) else {
        return State::Broken { program: None };
    };
    if written == manifest(&program) && can_run(&program) {
        State::On { program }
    } else {
        State::Broken {
            program: Some(program),
        }
    }
}

/// Lets `browser` start `program`. Gives back the file that was written.
pub fn install(browser: Browser, support: &Path, program: &Path) -> io::Result<PathBuf> {
    let file = browser.file(support);
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut text = serde_json::to_string_pretty(&manifest(program)).map_err(io::Error::other)?;
    text.push('\n');
    // Written beside, then renamed: a browser never reads half of it.
    let beside = file.with_extension("json.tmp");
    fs::write(&beside, text)?;
    fs::rename(&beside, &file)?;
    Ok(file)
}

/// Makes the file name `program` again, after the app was moved or brought up
/// to date. False when there was nothing to do.
///
/// Only a file Chjave.app wrote is touched, and only when it no longer
/// works: one that names another `chjave` is a choice of the person, and one
/// open to another extension is not ours.
pub fn repair(browser: Browser, support: &Path, program: &Path) -> io::Result<bool> {
    let State::Broken {
        program: Some(named),
    } = state(browser, support)
    else {
        return Ok(false);
    };
    let is_stale = named == program || !can_run(&named);
    if is_app_path(&named) && is_stale && is_ours(&fs::read(browser.file(support))?) {
        install(browser, support, program)?;
        return Ok(true);
    }
    Ok(false)
}

/// Whether Chjave wrote this file, now or in an older version: our name, and
/// no extension but ours.
fn is_ours(text: &[u8]) -> bool {
    let written: Value = serde_json::from_slice(text).unwrap_or_default();
    let ours: Vec<String> = EXTENSIONS.iter().map(|id| origin(id)).collect();
    written["name"] == HOST_NAME
        && written["allowed_origins"].as_array().is_some_and(|list| {
            !list.is_empty()
                && list.iter().all(|one| {
                    one.as_str()
                        .is_some_and(|one| ours.iter().any(|ours| ours == one))
                })
        })
}

/// Takes the file away. False when there was none. The folder stays: it
/// belongs to the browser, and other programs have theirs there.
pub fn uninstall(browser: Browser, support: &Path) -> io::Result<bool> {
    match fs::remove_file(browser.file(support)) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

fn manifest(program: &Path) -> Value {
    json!({
        "name": HOST_NAME,
        "description": "Chjave: fills passwords from your pass store",
        "path": program,
        "type": "stdio",
        "allowed_origins": EXTENSIONS.iter().map(|id| origin(id)).collect::<Vec<_>>(),
    })
}

/// Whether the program is there to stay: the file of the browser names it
/// by its place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Lasting,
    /// Built from the code and run in place: gone with `cargo clean`.
    BuildFolder,
    /// On a disk image, or where macOS runs an app it does not trust yet:
    /// that path will not exist tomorrow.
    Passing,
}

pub fn place(program: &Path) -> Place {
    let text = program.to_string_lossy();
    if text.starts_with("/Volumes/") || text.contains("/AppTranslocation/") {
        Place::Passing
    } else if ["/target/debug/", "/target/release/", "/Build/Products/"]
        .iter()
        .any(|folder| text.contains(folder))
    {
        Place::BuildFolder
    } else {
        Place::Lasting
    }
}

#[cfg(unix)]
fn can_run(program: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    program.is_absolute()
        && fs::metadata(program)
            .is_ok_and(|about| about.is_file() && about.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn can_run(program: &Path) -> bool {
    program.is_absolute() && program.is_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder like `~/Library/Application Support`, with a Chrome in it.
    fn support() -> tempfile::TempDir {
        let folder = tempfile::tempdir().unwrap();
        fs::create_dir_all(folder.path().join("Google/Chrome/Default")).unwrap();
        folder
    }

    fn this_program() -> PathBuf {
        std::env::current_exe().unwrap()
    }

    #[test]
    fn installs_one_file_and_takes_it_away() {
        let support = support();
        let program = this_program();
        assert_eq!(state(Browser::Chrome, support.path()), State::Off);

        let file = install(Browser::Chrome, support.path(), &program).unwrap();
        assert!(file.ends_with("Google/Chrome/NativeMessagingHosts/app.mindlet.chjave.json"));
        assert_eq!(
            state(Browser::Chrome, support.path()),
            State::On { program }
        );
        // Nothing else is left beside it.
        assert_eq!(fs::read_dir(file.parent().unwrap()).unwrap().count(), 1);

        assert!(uninstall(Browser::Chrome, support.path()).unwrap());
        assert!(!uninstall(Browser::Chrome, support.path()).unwrap());
        assert_eq!(state(Browser::Chrome, support.path()), State::Off);
    }

    #[test]
    fn the_file_names_our_extension_and_no_other() {
        let written = manifest(Path::new("/opt/homebrew/bin/chjave"));
        assert_eq!(
            written["allowed_origins"],
            json!(["chrome-extension://niekkmbbhhipcjobfahcnhfgngnclook/"])
        );
        assert_eq!(written["path"], "/opt/homebrew/bin/chjave");
        assert_eq!(written["type"], "stdio");
        // What Chrome accepts as a name.
        let name = written["name"].as_str().unwrap();
        assert!(
            name.bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte == b'.')
        );
    }

    #[test]
    fn a_browser_that_is_not_here_is_left_alone() {
        let support = support();
        assert_eq!(state(Browser::Brave, support.path()), State::Absent);
        assert!(!uninstall(Browser::Brave, support.path()).unwrap());
        assert!(!support.path().join("BraveSoftware").exists());
    }

    #[test]
    fn a_program_that_went_away_is_seen() {
        let support = support();
        let gone = support.path().join("chjave");
        install(Browser::Chrome, support.path(), &gone).unwrap();
        assert_eq!(
            state(Browser::Chrome, support.path()),
            State::Broken {
                program: Some(gone)
            }
        );
        let file = Browser::Chrome.file(support.path());
        fs::write(&file, "not json").unwrap();
        assert_eq!(
            state(Browser::Chrome, support.path()),
            State::Broken { program: None }
        );
    }

    #[test]
    fn a_file_open_to_another_extension_is_not_ours() {
        let support = support();
        let program = this_program();
        let file = install(Browser::Chrome, support.path(), &program).unwrap();
        let mut written = manifest(&program);
        written["allowed_origins"] =
            json!(["chrome-extension://aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/"]);
        fs::write(&file, written.to_string()).unwrap();
        assert_eq!(
            state(Browser::Chrome, support.path()),
            State::Broken {
                program: Some(program)
            }
        );
    }

    #[test]
    fn an_app_that_moved_is_found_again() {
        let support = support();
        let new = this_program();
        let on = State::On {
            program: new.clone(),
        };
        let now = || state(Browser::Chrome, support.path());
        let repair = || repair(Browser::Chrome, support.path(), &new).unwrap();
        // Never set up: nothing is added.
        assert!(!repair());
        assert_eq!(now(), State::Off);

        let moved = support.path().join("Chjave.app/Contents/Helpers/chjave");
        install(Browser::Chrome, support.path(), &moved).unwrap();
        assert!(repair());
        assert_eq!(now(), on);
        assert!(!repair(), "it works: nothing to do");

        // The `chjave` of the person, gone: theirs to put right.
        let other = support.path().join("bin/chjave");
        install(Browser::Chrome, support.path(), &other).unwrap();
        assert!(!repair());

        // Open to another extension: not ours.
        let mut written = manifest(&moved);
        written["allowed_origins"] =
            json!(["chrome-extension://aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/"]);
        fs::write(Browser::Chrome.file(support.path()), written.to_string()).unwrap();
        assert!(!repair());
    }

    #[test]
    fn a_place_that_will_not_last_is_known() {
        let place = |path: &str| place(Path::new(path));
        assert_eq!(place("/opt/homebrew/bin/chjave"), Place::Lasting);
        assert_eq!(
            place("/Applications/Chjave.app/Contents/Helpers/chjave"),
            Place::Lasting
        );
        assert_eq!(
            place("/Volumes/Chjave/Chjave.app/Contents/Helpers/chjave"),
            Place::Passing
        );
        assert_eq!(
            place("/private/var/folders/x/AppTranslocation/Y/d/Chjave.app/Contents/Helpers/chjave"),
            Place::Passing
        );
        assert_eq!(place("/src/chjave/target/debug/chjave"), Place::BuildFolder);
        assert_eq!(
            place("/src/app/build/Build/Products/Debug/Chjave.app/Contents/Helpers/chjave"),
            Place::BuildFolder
        );
    }
}
