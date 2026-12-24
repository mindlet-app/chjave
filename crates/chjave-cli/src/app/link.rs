//! `chjave` in the terminal, when it came with the app: a link to the
//! program inside Chjave.app, in a folder where the terminal looks.
//!
//! A link, not a copy: it follows the updates of the app. It is made when
//! the person asks, without the password of an administrator, and it never
//! takes the place of anything. A `chjave` already there, from `cargo` or
//! Homebrew, is the person's: it is named, and left alone.

use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use serde::Serialize;

use super::shell;
use crate::browser::is_app_path;

const NAME: &str = "chjave";
const VERSION_LIMIT: Duration = Duration::from_secs(2);

/// The folders of this Mac that matter here.
pub struct Folders {
    /// `~/.local/bin`: the person's own programs, by custom.
    pub own: PathBuf,
    /// The one of Homebrew. Its owner is the person who installed it.
    pub homebrew: PathBuf,
    /// Where cargo puts what it builds.
    pub cargo: PathBuf,
    /// Where the terminal looks, in order. None when its shell did not say.
    pub path: Option<Vec<PathBuf>>,
}

impl Folders {
    pub fn new(home: &Path, path: Option<Vec<PathBuf>>) -> Self {
        let homebrew = env::var_os("HOMEBREW_PREFIX")
            .map(PathBuf::from)
            .filter(|prefix| prefix.is_absolute())
            .unwrap_or_else(|| "/opt/homebrew".into());
        Self {
            own: home.join(".local/bin"),
            homebrew: homebrew.join("bin"),
            cargo: home.join(".cargo/bin"),
            path,
        }
    }

    fn is_in_path(&self, folder: &Path) -> bool {
        self.path
            .as_ref()
            .is_some_and(|path| path.iter().any(|one| one == folder))
    }

    /// Those of the terminal in its order, then the usual ones.
    fn all(&self) -> Vec<&Path> {
        let mut all: Vec<&Path> = Vec::new();
        let usual = [&self.own, &self.homebrew, &self.cargo];
        for folder in self.path.iter().flatten().chain(usual) {
            if !all.contains(&folder.as_path()) {
                all.push(folder);
            }
        }
        all
    }

    /// Where a new link goes: a folder the terminal already looks in, else
    /// `~/.local/bin`, which the person then adds to it.
    fn best(&self) -> &Path {
        [&self.own, &self.homebrew]
            .into_iter()
            .find(|folder| self.is_in_path(folder) && is_writable(folder))
            .unwrap_or(&self.own)
    }
}

/// Another `chjave` on this Mac.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Other {
    pub path: PathBuf,
    /// "0.3.0", when it says.
    pub version: Option<String>,
}

/// How things stand for the command.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct State {
    /// Our link, when there is one.
    pub link: Option<PathBuf>,
    /// The folder of the link, or where it would go.
    pub folder: PathBuf,
    /// The terminal looks in that folder.
    pub in_path: bool,
    /// A `chjave` that is not ours, found before our link or without one.
    pub other: Option<Other>,
}

/// Looks, and changes nothing.
pub fn state(program: &Path, folders: &Folders) -> State {
    let mut link = None;
    let mut other = None;
    for folder in folders.all() {
        let path = folder.join(NAME);
        if leads_to(&path, program) {
            link = Some(path);
            break;
        }
        if other.is_none() && is_program(&path) {
            other = Some(path);
        }
    }
    let folder = link
        .as_deref()
        .and_then(Path::parent)
        .unwrap_or_else(|| folders.best())
        .to_path_buf();
    State {
        in_path: folders.is_in_path(&folder),
        folder,
        link,
        other: other.map(|path| Other {
            version: version(&path),
            path,
        }),
    }
}

/// Why there is no link.
#[derive(Debug)]
pub enum Refused {
    /// Something is there already, or another `chjave` answers.
    Occupied(PathBuf),
    Io(io::Error),
}

/// Makes the link. Nothing is ever replaced, but a link of ours that leads
/// nowhere.
pub fn make(program: &Path, folders: &Folders) -> Result<(), Refused> {
    let now = state(program, folders);
    if now.link.is_some() {
        return Ok(());
    }
    if let Some(other) = now.other {
        return Err(Refused::Occupied(other.path));
    }
    fs::create_dir_all(&now.folder).map_err(Refused::Io)?;
    let path = now.folder.join(NAME);
    if is_lost(&path) {
        return point(&path, program).map_err(Refused::Io);
    }
    match symlink(program, &path) {
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Err(Refused::Occupied(path)),
        made => made.map_err(Refused::Io),
    }
}

/// Takes our links away, and nothing else.
pub fn remove(program: &Path, folders: &Folders) -> io::Result<()> {
    for folder in folders.all() {
        let path = folder.join(NAME);
        if leads_to(&path, program) || is_lost(&path) {
            fs::remove_file(path)?;
        }
    }
    Ok(())
}

/// Points our link to `program` again, after the app was moved.
pub fn repair(program: &Path, folders: &Folders) -> io::Result<bool> {
    let mut repaired = false;
    for folder in [&folders.own, &folders.homebrew] {
        let path = folder.join(NAME);
        if is_lost(&path) {
            point(&path, program)?;
            repaired = true;
        }
    }
    Ok(repaired)
}

/// Makes `path`, a link of ours, lead to `program`.
fn point(path: &Path, program: &Path) -> io::Result<()> {
    let beside = path.with_file_name(format!(".{NAME}.new"));
    match fs::remove_file(&beside) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    symlink(program, &beside)?;
    fs::rename(&beside, path)
}

/// Whether `path` is a link that ends at `program`.
fn leads_to(path: &Path, program: &Path) -> bool {
    path.is_symlink()
        && path
            .canonicalize()
            .is_ok_and(|end| program.canonicalize().is_ok_and(|program| program == end))
}

/// Whether `path` is a link to the program of an app that is no longer
/// there. Only Chjave makes such a link.
fn is_lost(path: &Path) -> bool {
    fs::read_link(path).is_ok_and(|target| is_app_path(&target) && !target.exists())
}

fn version(program: &Path) -> Option<String> {
    let said = shell::output(Command::new(program).arg("--version"), "\n", VERSION_LIMIT)?;
    let version = said.trim().strip_prefix("chjave ")?;
    let is_version = version.len() <= 32
        && version
            .chars()
            .all(|letter| letter.is_ascii_alphanumeric() || ".-+".contains(letter));
    is_version.then(|| version.to_string())
}

#[cfg(unix)]
fn symlink(program: &Path, path: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(program, path)
}

#[cfg(not(unix))]
fn symlink(_: &Path, _: &Path) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}

#[cfg(unix)]
fn is_program(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    fs::metadata(path).is_ok_and(|about| about.is_file() && about.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn is_program(path: &Path) -> bool {
    path.is_file()
}

#[cfg(unix)]
fn is_writable(folder: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let Ok(name) = std::ffi::CString::new(folder.as_os_str().as_bytes()) else {
        return false;
    };
    // SAFETY: `name` ends with a zero and lives through the call.
    folder.is_dir() && unsafe { libc::access(name.as_ptr(), libc::W_OK) } == 0
}

#[cfg(not(unix))]
fn is_writable(folder: &Path) -> bool {
    folder.is_dir()
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    /// A home, a Homebrew and an app, none of them real.
    struct Mac {
        root: tempfile::TempDir,
    }

    impl Mac {
        fn new() -> Self {
            let mac = Self {
                root: tempfile::tempdir().unwrap(),
            };
            fs::create_dir_all(mac.at("homebrew/bin")).unwrap();
            fs::create_dir_all(mac.at("home")).unwrap();
            mac.program("Apps/Chjave.app/Contents/Helpers/chjave", "0.4.0");
            mac
        }

        fn at(&self, path: &str) -> PathBuf {
            self.root.path().join(path)
        }

        fn app(&self) -> PathBuf {
            self.at("Apps/Chjave.app/Contents/Helpers/chjave")
        }

        fn program(&self, path: &str, version: &str) -> PathBuf {
            let path = self.at(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, format!("#!/bin/sh\necho chjave {version}\n")).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
            path
        }

        /// `path`: the folders of the terminal.
        fn folders(&self, path: &[&str]) -> Folders {
            Folders {
                own: self.at("home/.local/bin"),
                homebrew: self.at("homebrew/bin"),
                cargo: self.at("home/.cargo/bin"),
                path: Some(path.iter().map(|path| self.at(path)).collect()),
            }
        }
    }

    #[test]
    fn the_link_goes_where_the_terminal_looks() {
        let mac = Mac::new();
        let folders = mac.folders(&["homebrew/bin"]);
        let before = state(&mac.app(), &folders);
        assert_eq!((before.link, before.other), (None, None));
        assert!(before.in_path);

        make(&mac.app(), &folders).unwrap();
        let link = mac.at("homebrew/bin/chjave");
        let now = state(&mac.app(), &folders);
        assert_eq!(now.link.as_ref(), Some(&link));
        assert_eq!(fs::read_link(&link).unwrap(), mac.app());
        // Asked twice: still one.
        make(&mac.app(), &folders).unwrap();

        remove(&mac.app(), &folders).unwrap();
        assert!(!link.is_symlink());
        assert!(mac.app().exists(), "the link, not what it leads to");
    }

    #[test]
    fn without_a_good_folder_it_goes_in_the_home() {
        let mac = Mac::new();
        fs::set_permissions(mac.at("homebrew/bin"), fs::Permissions::from_mode(0o555)).unwrap();
        for folders in [
            mac.folders(&["homebrew/bin"]),
            Folders {
                path: None,
                ..mac.folders(&[])
            },
        ] {
            make(&mac.app(), &folders).unwrap();
            let now = state(&mac.app(), &folders);
            assert_eq!(now.link, Some(mac.at("home/.local/bin/chjave")));
            assert!(!now.in_path, "the terminal has to be told");
            remove(&mac.app(), &folders).unwrap();
        }
    }

    #[test]
    fn the_command_of_the_person_is_never_replaced() {
        let mac = Mac::new();
        let theirs = mac.program("home/.cargo/bin/chjave", "0.3.0");
        // Even when the terminal does not look there.
        for path in [&["home/.cargo/bin", "homebrew/bin"][..], &["homebrew/bin"]] {
            let folders = mac.folders(path);
            let now = state(&mac.app(), &folders);
            assert_eq!(
                now.other,
                Some(Other {
                    path: theirs.clone(),
                    version: Some("0.3.0".into())
                })
            );
            assert!(matches!(
                make(&mac.app(), &folders),
                Err(Refused::Occupied(path)) if path == theirs
            ));
            remove(&mac.app(), &folders).unwrap();
            assert!(theirs.exists());
        }
        assert!(!mac.at("homebrew/bin/chjave").exists());
    }

    #[test]
    fn what_is_in_the_way_stays() {
        let mac = Mac::new();
        let folders = mac.folders(&["homebrew/bin"]);
        let there = mac.at("homebrew/bin/chjave");
        // Not a program, and a link that leads nowhere: neither is ours.
        fs::write(&there, "notes").unwrap();
        assert!(matches!(
            make(&mac.app(), &folders),
            Err(Refused::Occupied(_))
        ));
        fs::remove_file(&there).unwrap();
        symlink(&mac.at("gone/chjave"), &there).unwrap();
        assert!(matches!(
            make(&mac.app(), &folders),
            Err(Refused::Occupied(_))
        ));
        assert!(!repair(&mac.app(), &folders).unwrap());
        remove(&mac.app(), &folders).unwrap();
        assert_eq!(fs::read_link(&there).unwrap(), mac.at("gone/chjave"));
    }

    #[test]
    fn an_app_that_moved_is_found_again() {
        let mac = Mac::new();
        let folders = mac.folders(&["homebrew/bin"]);
        assert!(!repair(&mac.app(), &folders).unwrap(), "nothing was asked");
        make(&mac.app(), &folders).unwrap();

        let moved = mac.program("Other/Chjave.app/Contents/Helpers/chjave", "0.4.0");
        // Two apps for now: the link still works, it is left as it is.
        assert!(!repair(&moved, &folders).unwrap());
        fs::remove_dir_all(mac.at("Apps")).unwrap();
        assert!(repair(&moved, &folders).unwrap());
        assert_eq!(fs::read_link(mac.at("homebrew/bin/chjave")).unwrap(), moved);
        assert!(!repair(&moved, &folders).unwrap());
        assert_eq!(fs::read_dir(mac.at("homebrew/bin")).unwrap().count(), 1);
    }

    #[test]
    fn another_command_found_first_is_said() {
        let mac = Mac::new();
        let folders = mac.folders(&["home/.cargo/bin", "homebrew/bin"]);
        make(&mac.app(), &folders).unwrap();
        let theirs = mac.program("home/.cargo/bin/chjave", "0.3.0");
        let now = state(&mac.app(), &folders);
        assert_eq!(now.link, Some(mac.at("homebrew/bin/chjave")));
        assert_eq!(now.other.map(|other| other.path), Some(theirs));
    }
}
