//! People who share a store, each with their own keys, with the real `gpg`
//! and `git` programs.
//!
//! A test that uses this is alone in its file: it sets environment
//! variables, shared by the whole process.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use chjave_core::gpg::{Gpg, Protection};
use chjave_core::store::Store;

/// Git reads nothing of this machine's settings.
pub fn only_our_git() {
    // SAFETY: this process runs one test, on one thread.
    unsafe {
        env::set_var("GIT_CONFIG_GLOBAL", "/dev/null");
        env::set_var("GIT_CONFIG_SYSTEM", "/dev/null");
        for role in ["AUTHOR", "COMMITTER"] {
            env::set_var(format!("GIT_{role}_NAME"), "Test");
            env::set_var(format!("GIT_{role}_EMAIL"), "test@example.com");
        }
    }
}

/// Someone with their own keys and their own store.
pub struct Someone {
    keys: PathBuf,
    pub fingerprint: String,
    pub store: Store,
}

impl Someone {
    pub fn new(here: &Path, name: &str) -> Self {
        let keys = here.join(format!("{name}-keys"));
        fs::create_dir_all(&keys).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&keys, fs::Permissions::from_mode(0o700)).unwrap();
        }
        be(&keys);
        let key = Gpg::find()
            .unwrap()
            .generate_key(name, &format!("{name}@example.com"), Protection::None)
            .unwrap();
        let recipients = vec![key.fingerprint.clone()];
        let store = Store::create(here.join(format!("{name}-store")), &recipients, true).unwrap();
        git(store.root(), &["config", "user.name", name]);
        Self {
            keys,
            fingerprint: key.fingerprint,
            store,
        }
    }

    /// What follows is done by this person.
    pub fn acts(&self) -> &Store {
        be(&self.keys);
        &self.store
    }
}

impl Drop for Someone {
    fn drop(&mut self) {
        let _ = Command::new("gpgconf")
            .arg("--homedir")
            .arg(&self.keys)
            .args(["--kill", "all"])
            .stderr(Stdio::null())
            .status();
    }
}

fn be(keys: &Path) {
    // SAFETY: this process runs one test, on one thread.
    unsafe { env::set_var("GNUPGHOME", keys) };
}

pub fn git(folder: &Path, arguments: &[&str]) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(folder)
        .args(arguments)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {arguments:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim().to_string()
}

pub fn last_message(folder: &Path) -> String {
    git(folder, &["log", "-1", "--format=%s"])
}

/// Every sync went well.
pub fn sync(store: &Store) {
    for (space, result) in store.sync().unwrap() {
        result.unwrap_or_else(|error| panic!("{space}: {error}"));
    }
}

pub fn is_clean(folder: &Path) -> bool {
    git(folder, &["status", "--porcelain"]).is_empty()
}
