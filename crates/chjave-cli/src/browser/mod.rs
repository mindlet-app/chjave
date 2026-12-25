//! Chjave in the browser: what the extension of `browser/extension` talks to.
//!
//! An extension cannot start a program, but a browser can, for the
//! extensions a program names in a small file. That is "native messaging"
//! (developer.chrome.com/docs/extensions/develop/concepts/native-messaging):
//!
//! - [`install`] writes that file for each browser, when the person asks;
//! - [`extension`] keeps the copy the browsers load, when Chjave.app brings
//!   it;
//! - [`host`] is `chjave` started by the browser: it reads one question,
//!   gives one answer, and ends. Nothing listens in between.

use std::env;
use std::io;
use std::path::{Path, PathBuf};

pub mod extension;
pub mod host;
pub mod install;

/// The name the extension calls, and the name of the file browsers look for.
pub const HOST_NAME: &str = "app.chjave";

/// That name until version 0.6, before Chjave had a domain of its own.
const FORMER_HOST_NAME: &str = "app.mindlet.chjave";

/// The extensions allowed to ask. The first one comes from the `key` of
/// `browser/extension/manifest.json`: a browser derives the same id from it
/// on every Mac. A store gives an id of its own: it is added here.
pub const EXTENSIONS: &[&str] = &["niekkmbbhhipcjobfahcnhfgngnclook"];

/// What the first argument starts with when a browser calls.
const SCHEME: &str = "chrome-extension://";

/// Who is calling, when a browser started this program: it gives the
/// address of the extension as first argument. None from a terminal.
pub fn caller(arguments: &[String]) -> Option<&str> {
    arguments
        .get(1)
        .map(String::as_str)
        .filter(|argument| argument.starts_with(SCHEME))
}

/// The address of an extension, as the file of the browser names it.
pub fn origin(id: &str) -> String {
    format!("{SCHEME}{id}/")
}

/// Whether `caller` is an extension of ours. The browser already checks it
/// against the file; this does not depend on what the file became.
pub fn is_allowed(caller: &str) -> bool {
    caller
        .strip_prefix(SCHEME)
        .map(|id| id.strip_suffix('/').unwrap_or(id))
        .is_some_and(|id| EXTENSIONS.contains(&id))
}

/// Where Chjave.app holds this program, from the app itself.
const IN_APP: &str = "Contents/Helpers/chjave";

/// Whether `path` is written as the place of this program in an app.
pub fn is_app_path(path: &Path) -> bool {
    path.ends_with(IN_APP)
        && path
            .ancestors()
            .nth(3)
            .and_then(Path::extension)
            .is_some_and(|extension| extension == "app")
}

/// The place of `program` in Chjave.app, links followed. None when it does
/// not come from the app.
pub fn in_app(program: &Path) -> Option<PathBuf> {
    program
        .canonicalize()
        .ok()
        .filter(|program| is_app_path(program))
}

/// Where this program is, to be started again from there. A link is kept as
/// it is: `/opt/homebrew/bin/chjave` stays through the updates, what it
/// points to does not. The one of the app is named by its place in the app:
/// the link to it may be taken away.
pub fn this_program() -> io::Result<PathBuf> {
    let program = std::path::absolute(env::current_exe()?)?;
    Ok(in_app(&program).unwrap_or(program))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    const MANIFEST: &str = include_str!("../../../../browser/extension/manifest.json");

    fn manifest() -> serde_json::Value {
        serde_json::from_str(MANIFEST).unwrap()
    }

    #[test]
    fn the_id_is_the_one_of_the_key_in_the_manifest() {
        // The first 16 bytes of the SHA-256 of the key, each half byte
        // written with a letter from a to p.
        let key = manifest()["key"].as_str().unwrap().to_string();
        let key = data_encoding::BASE64.decode(key.as_bytes()).unwrap();
        let id: String = Sha256::digest(&key)[..16]
            .iter()
            .flat_map(|byte| [byte >> 4, byte & 15])
            .map(|half| char::from(b'a' + half))
            .collect();
        assert_eq!(id, EXTENSIONS[0]);
    }

    #[test]
    fn the_extension_asks_for_nothing_more_than_it_needs() {
        let manifest = manifest();
        assert_eq!(
            manifest["permissions"],
            serde_json::json!(["activeTab", "scripting", "nativeMessaging"])
        );
        for door in [
            "host_permissions",
            "optional_host_permissions",
            "optional_permissions",
            "content_scripts",
            "web_accessible_resources",
            "externally_connectable",
        ] {
            assert!(manifest.get(door).is_none(), "{door}");
        }
        assert_eq!(
            manifest["version"],
            env!("CARGO_PKG_VERSION"),
            "a new version of Chjave: write it in browser/extension/manifest.json too"
        );
    }

    #[test]
    fn the_program_of_an_app_is_known_by_its_place() {
        let is = |path: &str| is_app_path(Path::new(path));
        assert!(is("/Applications/Chjave.app/Contents/Helpers/chjave"));
        assert!(is("/Users/ada/Apps/Chjave 2.app/Contents/Helpers/chjave"));
        assert!(!is("/Applications/Chjave.app/Contents/MacOS/Chjave"));
        assert!(!is("/Users/ada/Contents/Helpers/chjave"));
        assert!(!is("/Users/ada/.cargo/bin/chjave"));
        assert!(!is("chjave"));
    }

    #[test]
    fn only_our_extension_is_listened_to() {
        assert!(is_allowed(&origin(EXTENSIONS[0])));
        assert!(is_allowed(origin(EXTENSIONS[0]).trim_end_matches('/')));
        for caller in [
            "",
            "chrome-extension://",
            "chrome-extension:///",
            "chrome-extension://aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/",
            "chrome-extension://niekkmbbhhipcjobfahcnhfgngnclook//",
            "chrome-extension://niekkmbbhhipcjobfahcnhfgngnclook/popup.html",
            "chrome-extension://niekkmbbhhipcjobfahcnhfgngnclookx/",
            "https://niekkmbbhhipcjobfahcnhfgngnclook/",
        ] {
            assert!(!is_allowed(caller), "{caller}");
        }
    }

    #[test]
    fn a_browser_is_told_from_a_terminal() {
        let words = |list: &[&str]| list.iter().map(|word| word.to_string()).collect::<Vec<_>>();
        assert_eq!(caller(&words(&["chjave"])), None);
        assert_eq!(caller(&words(&["chjave", "github"])), None);
        let ours = origin(EXTENSIONS[0]);
        assert_eq!(caller(&words(&["chjave", &ours])), Some(ours.as_str()));
    }
}
