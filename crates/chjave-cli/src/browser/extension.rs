//! The extension Chjave.app brings, in a folder of its own.
//!
//! A browser loads an unpacked extension from a folder, and reads that
//! folder again each time it starts. The one inside the app would not do:
//! the app can be moved, and nobody finds a folder in there. So it is copied
//! to Chjave's own folder when the person sets a browser up, and brought up
//! to date when the app is.
//!
//! A `chjave` installed alone (`cargo install`) brings no extension: the
//! person loads the one of the project.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use chjave_core::usage;
use serde_json::Value;

use super::in_app;

/// The folder of the app that holds the extension, from `Contents`.
const SHIPPED: &str = "Resources/browser-extension";
const MANIFEST: &str = "manifest.json";

/// The extension that came with `program`, when it is the one of an app.
pub fn shipped(program: &Path) -> Option<PathBuf> {
    let program = in_app(program)?;
    let folder = program.parent()?.parent()?.join(SHIPPED);
    folder.join(MANIFEST).is_file().then_some(folder)
}

/// Where the browsers load it from. It never changes: they remember it.
pub fn folder() -> PathBuf {
    usage::default_data_dir().join("browser-extension")
}

/// Puts the extension in `folder`, or brings the one there up to date.
/// False when there was nothing to do.
pub fn copy(shipped: &Path, folder: &Path) -> io::Result<bool> {
    if fs::symlink_metadata(folder).is_ok() {
        if !is_ours(shipped, folder) {
            return Err(io::Error::from(io::ErrorKind::AlreadyExists));
        }
        if is_same(shipped, folder)? {
            return Ok(false);
        }
    }
    // Made beside, then put in place: a browser never reads half of it.
    let beside = folder.with_extension("new");
    let old = folder.with_extension("old");
    for left_over in [&beside, &old] {
        remove_folder(left_over)?;
    }
    copy_folder(shipped, &beside)?;
    match fs::rename(folder, &old) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    fs::rename(&beside, folder)?;
    remove_folder(&old)?;
    Ok(true)
}

/// Brings the copy up to date, if there is one: the person set it up once.
pub fn update(shipped: &Path, folder: &Path) -> io::Result<bool> {
    if is_ours(shipped, folder) {
        copy(shipped, folder)
    } else {
        Ok(false)
    }
}

/// Takes the copy away. What is not ours stays.
pub fn remove(shipped: &Path, folder: &Path) -> io::Result<()> {
    if is_ours(shipped, folder) {
        remove_folder(folder)
    } else {
        Ok(())
    }
}

/// Whether `folder` holds a copy of our extension, of any version: a real
/// folder, whose manifest has our key. A link to a folder of the person (the
/// project, say) is theirs.
pub fn is_ours(shipped: &Path, folder: &Path) -> bool {
    let key = |folder: &Path| -> Option<String> {
        let text = fs::read(folder.join(MANIFEST)).ok()?;
        let manifest: Value = serde_json::from_slice(&text).ok()?;
        manifest["key"].as_str().map(str::to_string)
    };
    fs::symlink_metadata(folder).is_ok_and(|about| about.is_dir())
        && key(folder).is_some()
        && key(folder) == key(shipped)
}

/// Whether every file of `shipped` is in `folder`, as it is. What Finder
/// adds there (`.DS_Store`) does not count.
fn is_same(shipped: &Path, folder: &Path) -> io::Result<bool> {
    for item in fs::read_dir(shipped)? {
        let item = item?;
        let copied = folder.join(item.file_name());
        let same = if item.file_type()?.is_dir() {
            copied.is_dir() && is_same(&item.path(), &copied)?
        } else {
            fs::read(copied)
                .is_ok_and(|there| fs::read(item.path()).is_ok_and(|here| here == there))
        };
        if !same {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Copies the files, not what macOS noted about them: an app that was
/// downloaded has its files marked, and the mark would follow.
fn copy_folder(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for item in fs::read_dir(from)? {
        let item = item?;
        let target = to.join(item.file_name());
        if item.file_type()?.is_dir() {
            copy_folder(&item.path(), &target)?;
        } else {
            fs::write(target, fs::read(item.path())?)?;
        }
    }
    Ok(())
}

fn remove_folder(folder: &Path) -> io::Result<()> {
    match fs::remove_dir_all(folder) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An app of version `version`, and the place its extension goes.
    fn app(version: &str) -> (tempfile::TempDir, PathBuf, PathBuf) {
        let folder = tempfile::tempdir().unwrap();
        let contents = folder.path().join("Chjave.app/Contents");
        let shipped = contents.join(SHIPPED);
        fs::create_dir_all(contents.join("Helpers")).unwrap();
        fs::write(contents.join("Helpers/chjave"), "").unwrap();
        fs::create_dir_all(shipped.join("fonts")).unwrap();
        write_manifest(&shipped, version);
        fs::write(shipped.join("fonts/Inter.ttf"), "letters").unwrap();
        let copy = folder.path().join("data/browser-extension");
        (folder, shipped, copy)
    }

    fn write_manifest(folder: &Path, version: &str) {
        let text = format!(r#"{{"key":"abc","version":"{version}"}}"#);
        fs::write(folder.join(MANIFEST), text).unwrap();
    }

    #[test]
    fn only_an_app_brings_an_extension() {
        let (folder, shipped, _) = app("1.0.0");
        let contents = folder.path().join("Chjave.app/Contents");
        let shipped = shipped.canonicalize().unwrap();
        assert_eq!(
            super::shipped(&contents.join("Helpers/chjave")),
            Some(shipped.clone())
        );
        assert_eq!(super::shipped(Path::new("/opt/homebrew/bin/chjave")), None);
        #[cfg(unix)]
        {
            let link = folder.path().join("chjave");
            std::os::unix::fs::symlink(contents.join("Helpers/chjave"), &link).unwrap();
            assert_eq!(super::shipped(&link), Some(shipped));
        }
    }

    #[test]
    fn it_is_copied_once_then_kept_up_to_date() {
        let (_folder, shipped, folder) = app("1.0.0");
        // Never set up: an update of the app adds nothing.
        assert!(!update(&shipped, &folder).unwrap());
        assert!(!folder.exists());

        assert!(copy(&shipped, &folder).unwrap());
        assert_eq!(
            fs::read(folder.join("fonts/Inter.ttf")).unwrap(),
            b"letters"
        );
        // Looked at in Finder: still the same.
        fs::write(folder.join(".DS_Store"), "x").unwrap();
        assert!(!update(&shipped, &folder).unwrap());

        write_manifest(&shipped, "1.1.0");
        fs::remove_file(shipped.join("fonts/Inter.ttf")).unwrap();
        assert!(update(&shipped, &folder).unwrap());
        let manifest = fs::read_to_string(folder.join(MANIFEST)).unwrap();
        assert!(manifest.contains("1.1.0"));
        // What the new version dropped is gone, and nothing is left beside.
        assert!(!folder.join("fonts/Inter.ttf").exists());
        assert_eq!(fs::read_dir(folder.parent().unwrap()).unwrap().count(), 1);

        remove(&shipped, &folder).unwrap();
        assert!(!folder.exists());
    }

    #[test]
    fn a_folder_that_is_not_ours_is_left_alone() {
        let (_folder, shipped, folder) = app("1.0.0");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("notes.txt"), "mine").unwrap();
        assert!(copy(&shipped, &folder).is_err());
        assert!(!update(&shipped, &folder).unwrap());
        remove(&shipped, &folder).unwrap();
        assert!(folder.join("notes.txt").exists());

        #[cfg(unix)]
        {
            let project = folder.with_file_name("project");
            copy_folder(&shipped, &project).unwrap();
            fs::remove_dir_all(&folder).unwrap();
            std::os::unix::fs::symlink(&project, &folder).unwrap();
            assert!(copy(&shipped, &folder).is_err());
            remove(&shipped, &folder).unwrap();
            assert!(project.join(MANIFEST).exists());
        }
    }
}
