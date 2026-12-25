//! A world of its own for the tests that run the real `gpg` and `git`: keys,
//! stores and settings made for the occasion in a temporary folder, and
//! nothing of the person running the tests.
//!
//! A test that uses this is alone in its file: it sets environment
//! variables, shared by the whole process.

// Each test takes what it needs of it.
#![allow(dead_code)]

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use chjave_core::gpg::{Gpg, Protection};
use chjave_core::store::Store;

/// Without `gpg` and `git`, a test says so and passes.
pub fn is_possible() -> bool {
    let is_possible = is_installed("gpg") && is_installed("git");
    if !is_possible {
        eprintln!("skipped: gpg and git are needed");
    }
    is_possible
}

fn is_installed(program: &str) -> bool {
    Command::new(program)
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok()
}

/// From now on, `here` is the home of this process, and `person` signs the
/// commits that do not say who does. HOME counts: libgit2 reads the settings
/// of Git there, whatever the other variables say.
pub fn live_in(here: &Path, person: &str) {
    // SAFETY: this process runs one test, on one thread.
    unsafe {
        env::set_var("HOME", here);
        env::set_var("GIT_CONFIG_GLOBAL", "/dev/null");
        env::set_var("GIT_CONFIG_NOSYSTEM", "1");
        for role in ["AUTHOR", "COMMITTER"] {
            env::set_var(format!("GIT_{role}_NAME"), person);
            env::set_var(format!("GIT_{role}_EMAIL"), "ada@example.com");
        }
        env::remove_var("PASSWORD_STORE_DIR");
    }
}

/// A GnuPG home. Stops its agent when dropped.
pub struct GpgHome(pub PathBuf);

impl GpgHome {
    pub fn new(folder: PathBuf) -> Self {
        fs::create_dir_all(&folder).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&folder, fs::Permissions::from_mode(0o700)).unwrap();
        }
        // Never a window asking for a passphrase: a test that needs one
        // fails instead of waiting.
        let settings = "pinentry-program /usr/bin/false\n";
        fs::write(folder.join("gpg-agent.conf"), settings).unwrap();
        Self(folder)
    }

    /// GnuPG works with this home from now on.
    pub fn enter(&self) {
        // SAFETY: this process runs one test, on one thread.
        unsafe { env::set_var("GNUPGHOME", &self.0) };
    }

    /// `gpg` with this home, whichever one was entered.
    pub fn gpg(&self, arguments: &[&str]) -> String {
        run(Command::new("gpg")
            .arg("--homedir")
            .arg(&self.0)
            .args(["--batch", "--pinentry-mode", "loopback"])
            .args(arguments))
    }

    /// Makes a key pair that `passphrase` protects, or nothing when it is
    /// empty. Returns its fingerprint.
    pub fn make_key(&self, user_id: &str, passphrase: &str) -> String {
        self.gpg(&[
            "--passphrase",
            passphrase,
            "--quick-generate-key",
            user_id,
            "default",
            "default",
            "never",
        ]);
        self.gpg(&["--with-colons", "--list-secret-keys", user_id])
            .lines()
            .find_map(|line| line.strip_prefix("fpr:"))
            .and_then(|rest| rest.split(':').find(|field| !field.is_empty()))
            .expect("a fingerprint")
            .to_string()
    }
}

impl Drop for GpgHome {
    fn drop(&mut self) {
        let _ = Command::new("gpgconf")
            .arg("--homedir")
            .arg(&self.0)
            .args(["--kill", "all"])
            .stderr(Stdio::null())
            .status();
    }
}

/// Someone with their own keys and their own store.
pub struct Someone {
    keys: GpgHome,
    pub fingerprint: String,
    pub store: Store,
}

impl Someone {
    pub fn new(here: &Path, name: &str) -> Self {
        let keys = GpgHome::new(here.join(format!("{name}-keys")));
        keys.enter();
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
        self.keys.enter();
        &self.store
    }
}

/// What a program that went well wrote.
pub fn run(command: &mut Command) -> String {
    let output = command
        .stdin(Stdio::null())
        .output()
        .expect("the program runs");
    assert!(
        output.status.success(),
        "{command:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

pub fn git(folder: &Path, arguments: &[&str]) -> String {
    let said = run(Command::new("git").arg("-C").arg(folder).args(arguments));
    said.trim().to_string()
}

/// An empty repository to share, in `folder`. Returns its address.
pub fn make_remote(folder: &Path) -> String {
    let address = folder.to_str().unwrap();
    run(Command::new("git").args(["init", "-q", "--bare", "-b", "main", address]));
    address.to_string()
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
