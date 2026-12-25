//! The world a test of the `chjave` program lives in: a temporary folder
//! with a GnuPG home, a key made for the occasion (no passphrase), a store,
//! and an environment that knows nothing else. Nothing here can read or
//! change the store and the keys of the person running the tests.

// Each program of tests takes what it needs of it.
#![allow(dead_code)]

use std::cell::RefCell;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// A throwaway world: keys, store, data folder, clipboard.
pub struct Sandbox {
    pub folder: tempfile::TempDir,
    /// The fingerprint of the key made for this sandbox.
    pub key: String,
    /// The GnuPG homes made here: each has its own agent to stop.
    homes: RefCell<Vec<PathBuf>>,
}

impl Sandbox {
    /// `None` when `gpg` or `git` is missing: the test is skipped.
    pub fn new() -> Option<Self> {
        if !is_installed("gpg") || !is_installed("git") {
            eprintln!("skipped: gpg and git are needed");
            return None;
        }
        let mut sandbox = Self {
            folder: tempfile::tempdir().unwrap(),
            key: String::new(),
            homes: RefCell::default(),
        };
        sandbox.key = sandbox.make_key("gnupg", "Ada Example <ada@example.com>");
        Some(sandbox)
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    /// A command that only knows this sandbox. Nothing of the real
    /// environment is kept, except where to find programs.
    pub fn isolated(&self, program: &str) -> Command {
        let mut command = Command::new(program);
        command
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .env("HOME", self.folder.path())
            .env("PASSWORD_STORE_DIR", self.path("store"))
            .env("GNUPGHOME", self.path("gnupg"))
            .env("CHJAVE_DATA_DIR", self.path("data"))
            .env("CHJAVE_CLIPBOARD_FILE", self.path("clipboard"))
            // Never the real program: a test that needs GitHub writes one.
            .env("CHJAVE_GH", self.path("gh"))
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", "Ada Example")
            .env("GIT_AUTHOR_EMAIL", "ada@example.com")
            .env("GIT_COMMITTER_NAME", "Ada Example")
            .env("GIT_COMMITTER_EMAIL", "ada@example.com")
            .env("LC_ALL", "en_US.UTF-8");
        command
    }

    pub fn chjave(&self) -> Command {
        self.isolated(env!("CARGO_BIN_EXE_chjave"))
    }

    /// An empty folder of the sandbox where GnuPG keeps keys.
    pub fn make_gpg_home(&self, name: &str) -> PathBuf {
        let home = self.path(name);
        fs::create_dir_all(&home).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&home, fs::Permissions::from_mode(0o700)).unwrap();
        }
        self.homes.borrow_mut().push(home.clone());
        home
    }

    /// Makes a key pair without a passphrase in the GnuPG home `home`, which
    /// is created if need be. Returns its fingerprint.
    pub fn make_key(&self, home: &str, user_id: &str) -> String {
        let home = self.make_gpg_home(home);
        let gpg = |arguments: &[&str]| {
            let mut command = self.isolated("gpg");
            wrote(command.env("GNUPGHOME", &home).args(arguments))
        };
        gpg(&[
            "--batch",
            "--pinentry-mode",
            "loopback",
            "--passphrase",
            "",
            "--quick-generate-key",
            user_id,
            "default",
            "default",
            "never",
        ]);
        gpg(&["--batch", "--with-colons", "--list-secret-keys", user_id])
            .lines()
            .find_map(|line| line.strip_prefix("fpr:"))
            .and_then(|rest| rest.split(':').find(|field| !field.is_empty()))
            .expect("a fingerprint")
            .to_string()
    }

    pub fn git(&self, folder: &Path, arguments: &[&str]) -> String {
        let mut command = self.isolated("git");
        wrote(command.arg("-C").arg(folder).args(arguments))
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        for home in self.homes.borrow().iter() {
            let _ = Command::new("gpgconf")
                .arg("--homedir")
                .arg(home)
                .args(["--kill", "all"])
                .stderr(Stdio::null())
                .status();
        }
    }
}

pub fn is_installed(program: &str) -> bool {
    Command::new(program)
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok()
}

/// Runs the command to its end, away from any terminal.
pub fn finish(command: &mut Command, input: Option<&[u8]>) -> Output {
    let stdin = if input.is_some() {
        Stdio::piped()
    } else {
        Stdio::null()
    };
    let mut child = command
        .stdin(stdin)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the program starts");
    if let Some(input) = input {
        // A program that refuses to read closes its side: not our concern.
        let _ = child.stdin.take().unwrap().write_all(input);
    }
    child.wait_with_output().unwrap()
}

/// What a program that went well wrote.
fn wrote(command: &mut Command) -> String {
    let output = finish(command, None);
    assert!(
        output.status.success(),
        "{command:?}: {}",
        text(&output.stderr)
    );
    text(&output.stdout)
}

pub fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}
