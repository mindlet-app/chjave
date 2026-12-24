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

    /// Gives `folder` a repository of its own, linked to a bare one next to
    /// the store. By hand, as somebody without Chjave would.
    pub fn own_repository(&self, folder: &str) -> PathBuf {
        let space = self.path("store").join(folder);
        let list = space.join(".gpg-id");
        fs::create_dir_all(&space).unwrap();
        if !list.exists() {
            fs::write(&list, format!("{}\n", self.key)).unwrap();
        }
        let remote = self.path(&format!("{}.git", folder.replace('/', "-")));
        let address = remote.to_str().unwrap();
        let here = self.folder.path();
        self.git(here, &["init", "-q", "--bare", "-b", "main", address]);
        for step in [
            &["init", "-q", "-b", "main"][..],
            &["add", "--all"],
            &["commit", "-q", "-m", "Create the shared folder"],
            &["remote", "add", "origin", address],
            &["push", "-q", "--set-upstream", "origin", "main"],
        ] {
            self.git(&space, step);
        }
        let store = self.path("store");
        fs::write(store.join(".gitignore"), format!("/{folder}/\n")).unwrap();
        self.git(
            &store,
            &["rm", "-rq", "--cached", "--ignore-unmatch", folder],
        );
        self.git(&store, &["add", ".gitignore"]);
        let message = format!("Give {folder} its own repository");
        self.git(&store, &["commit", "-q", "-m", &message]);
        remote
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
