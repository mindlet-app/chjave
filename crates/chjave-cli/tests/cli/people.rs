//! A second fake person, Camille, with keys of their own: what sharing
//! needs to be tested.

use super::{Run, Sandbox, finish};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

/// Where Camille's keys are, in the sandbox.
pub const HOME: &str = "camille";

impl Sandbox {
    /// Makes Camille's key. Returns its fingerprint, and the public half in
    /// a file, as it would arrive by message.
    pub fn camille(&self) -> (String, PathBuf) {
        let home = self.path(HOME);
        fs::create_dir_all(&home).unwrap();
        fs::set_permissions(&home, fs::Permissions::from_mode(0o700)).unwrap();
        let fingerprint = self.make_key(&home, "Camille Rossi <camille@example.com>");
        let file = self.path("camille.asc");
        let exported = self
            .isolated("gpg")
            .env("GNUPGHOME", &home)
            .args(["--batch", "--armor", "--output"])
            .arg(&file)
            .args(["--export", &fingerprint])
            .status()
            .unwrap();
        assert!(exported.success());
        (fingerprint, file)
    }

    /// The same store, opened with Camille's keys.
    pub fn as_camille(&self, arguments: &[&str]) -> Run {
        finish(
            self.chjave()
                .env("GNUPGHOME", self.path(HOME))
                .env("CHJAVE_DATA_DIR", self.path("camille-data"))
                .args(arguments),
            None,
        )
    }

    /// An empty folder that Ada and Camille both read.
    pub fn shared_folder(&self, folder: &str) -> String {
        let (camille, file) = self.camille();
        // Ada learns the key, and records that it was checked: GnuPG does not
        // encrypt for a key nobody vouches for.
        for step in [
            &["--import", file.to_str().unwrap()][..],
            &["--yes", "--quick-lsign-key", &camille],
        ] {
            let done = self
                .isolated("gpg")
                .args(["--batch", "--quiet"])
                .args(step)
                .output()
                .unwrap();
            assert!(done.status.success(), "{step:?}");
        }
        let store = self.path("store");
        fs::create_dir_all(store.join(folder)).unwrap();
        fs::write(
            store.join(folder).join(".gpg-id"),
            format!("{}\n{camille}\n", self.key),
        )
        .unwrap();
        self.git(&store, &["add", "."]);
        self.git(&store, &["commit", "--quiet", "--message", "Share"]);
        camille
    }

    /// Adds an entry with a password that says which entry it is.
    pub fn add_entry(&self, path: &str) {
        let added = self.run_with_input(
            &["add", path, "--password-stdin", "--user", "ops@example.com"],
            &format!("pw-{path}\n"),
        );
        assert_eq!(added.code, 0, "{}", added.err);
    }

    pub fn paths(&self) -> Vec<String> {
        let listed = self.run(&["ls"]);
        listed.out.lines().map(str::to_string).collect()
    }

    pub fn last_message(&self) -> String {
        let log = self.git(&self.path("store"), &["log", "--format=%s", "-1"]);
        log.trim().to_string()
    }
}
