//! The real `chjave` program, run as a script would run it.
//!
//! Every test builds its own world in a temporary folder: a GnuPG home
//! with a key made for the occasion (no passphrase), a store, and when
//! needed a Git remote that is just another folder. The program is started
//! with an environment that only knows that world, so nothing here can
//! read or change the store and the keys of the person running the tests.
//!
//! The tests need `gpg` and `git`. Without them they say so and pass.
//!
//! What is not tested here, because it needs a terminal: the selector and
//! the questions of `chjave add`. Their logic and their drawing are tested
//! next to their code (`picker/`, `commands/add/form.rs`).
//!
//! The newer commands have their tests in `cli/`, one file per command.

#[path = "cli/completion.rs"]
mod completion;
#[path = "cli/edit.rs"]
mod edit;
#[path = "cli/file.rs"]
mod file;
#[path = "cli/log.rs"]
mod log;
#[path = "cli/mv.rs"]
mod mv;
#[path = "cli/people.rs"]
mod people;
#[path = "cli/quoting.rs"]
mod quoting;
#[path = "cli/restore.rs"]
mod restore;
#[path = "cli/rm.rs"]
mod rm;
#[path = "cli/share.rs"]
mod share;
#[path = "cli/space.rs"]
mod space;
#[path = "cli/spaces.rs"]
mod spaces;

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;

const OTP_URI: &str = "otpauth://totp/GitHub:ada?secret=JBSWY3DPEHPK3PXP&issuer=GitHub";
const PASSWORD: &str = "correct horse battery";

/// What a run of `chjave` left behind.
struct Run {
    code: i32,
    out: String,
    err: String,
}

impl Run {
    fn json(&self) -> Value {
        serde_json::from_str(&self.out)
            .unwrap_or_else(|error| panic!("not JSON ({error}): {}", self.out))
    }
}

/// A throwaway world: keys, store, data folder, clipboard.
struct Sandbox {
    folder: tempfile::TempDir,
    /// The fingerprint of the key made for this sandbox.
    key: String,
}

impl Sandbox {
    /// `None` when `gpg` or `git` is missing: the test is skipped.
    fn new() -> Option<Self> {
        if !installed("gpg") || !installed("git") {
            eprintln!("skipped: gpg and git are needed");
            return None;
        }
        let folder = tempfile::tempdir().unwrap();
        let gnupg = folder.path().join("gnupg");
        fs::create_dir_all(&gnupg).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&gnupg, fs::Permissions::from_mode(0o700)).unwrap();
        }
        let mut sandbox = Self {
            folder,
            key: String::new(),
        };
        sandbox.key = sandbox.make_key(&gnupg, "Ada Example <ada@example.com>");
        Some(sandbox)
    }

    /// A sandbox with a store in it, created by `chjave init`.
    fn with_store() -> Option<Self> {
        let sandbox = Self::new()?;
        let init = sandbox.run(&["init"]);
        assert_eq!(init.code, 0, "{}", init.err);
        Some(sandbox)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    /// A command that only knows this sandbox. Nothing of the real
    /// environment is kept, except where to find programs.
    fn isolated(&self, program: &str) -> Command {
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

    fn chjave(&self) -> Command {
        self.isolated(env!("CARGO_BIN_EXE_chjave"))
    }

    fn run(&self, arguments: &[&str]) -> Run {
        finish(self.chjave().args(arguments), None)
    }

    /// The same, as a French speaker.
    fn run_fr(&self, arguments: &[&str]) -> Run {
        finish(
            self.chjave().env("LC_ALL", "fr_FR.UTF-8").args(arguments),
            None,
        )
    }

    fn run_with_input(&self, arguments: &[&str], input: &str) -> Run {
        finish(self.chjave().args(arguments), Some(input))
    }

    fn git(&self, folder: &Path, arguments: &[&str]) -> String {
        let output = self
            .isolated("git")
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
        String::from_utf8_lossy(&output.stdout).into_owned()
    }

    /// Makes a key pair without a passphrase in `home`; returns its
    /// fingerprint.
    fn make_key(&self, home: &Path, user_id: &str) -> String {
        let gpg = |arguments: &[&str]| {
            let output = self
                .isolated("gpg")
                .env("GNUPGHOME", home)
                .args(arguments)
                .stdin(Stdio::null())
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "gpg {arguments:?}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            String::from_utf8_lossy(&output.stdout).into_owned()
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
        gpg(&["--batch", "--with-colons", "--list-secret-keys"])
            .lines()
            .find_map(|line| line.strip_prefix("fpr:"))
            .and_then(|rest| rest.split(':').find(|field| !field.is_empty()))
            .expect("a fingerprint")
            .to_string()
    }

    /// Adds the entry every test reads: a password, a username, an
    /// address and a two-factor code.
    fn add_github(&self) {
        let added = self.run_with_input(
            &[
                "add",
                "mindlet/github",
                "--user",
                "ada@example.com",
                "--url",
                "github.com",
                "--password-stdin",
                "--otp-stdin",
            ],
            &format!("{PASSWORD}\n{OTP_URI}\n"),
        );
        assert_eq!(added.code, 0, "{}", added.err);
    }

    /// Gives the store a remote: a bare repository in the sandbox.
    fn add_remote(&self) -> PathBuf {
        let remote = self.path("remote.git");
        let created = self
            .isolated("git")
            .args(["init", "--quiet", "--bare", "--initial-branch=main"])
            .arg(&remote)
            .output()
            .unwrap();
        assert!(created.status.success());
        let store = self.path("store");
        self.git(
            &store,
            &["remote", "add", "origin", remote.to_str().unwrap()],
        );
        self.git(
            &store,
            &["push", "--quiet", "--set-upstream", "origin", "main"],
        );
        remote
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        // Each GnuPG home starts its own agent: stop it with the sandbox.
        for home in ["gnupg", people::HOME, "nour"] {
            let _ = Command::new("gpgconf")
                .arg("--homedir")
                .arg(self.path(home))
                .args(["--kill", "all"])
                .stderr(Stdio::null())
                .status();
        }
    }
}

fn installed(program: &str) -> bool {
    Command::new(program)
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok()
}

/// Runs the command, away from any terminal, and collects what it wrote.
fn finish(command: &mut Command, input: Option<&str>) -> Run {
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    command.stdin(if input.is_some() {
        Stdio::piped()
    } else {
        Stdio::null()
    });
    let mut child = command.spawn().expect("chjave starts");
    if let Some(input) = input {
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
    }
    let output = child.wait_with_output().unwrap();
    Run {
        code: output.status.code().unwrap_or(-1),
        out: String::from_utf8_lossy(&output.stdout).into_owned(),
        err: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

/// True if the text carries a terminal escape sequence.
fn has_escape(text: &str) -> bool {
    text.contains('\u{1b}')
}

#[test]
fn init_creates_a_store_then_add_and_show_work() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };

    let init = sandbox.run(&["init"]);
    assert_eq!(init.code, 0, "{}", init.err);
    assert!(init.out.contains("Welcome to Chjave."), "{}", init.out);
    assert!(init.err.contains("Chjave is ready."), "{}", init.err);
    let id_file = fs::read_to_string(sandbox.path("store/.gpg-id")).unwrap();
    assert_eq!(id_file.trim(), sandbox.key);
    assert!(sandbox.path("store/.git").exists());

    sandbox.add_github();
    assert!(sandbox.path("store/mindlet/github.gpg").exists());
    let log = sandbox.git(&sandbox.path("store"), &["log", "--format=%s", "-1"]);
    assert_eq!(log.trim(), "Add mindlet/github");

    // Not a terminal: the password, alone, and nothing else.
    let shown = sandbox.run(&["show", "mindlet/github"]);
    assert_eq!(shown.code, 0, "{}", shown.err);
    assert_eq!(shown.out, format!("{PASSWORD}\n"));
    assert_eq!(shown.err, "");

    // A second init changes nothing and says the store was found.
    let again = sandbox.run_fr(&["init"]);
    assert_eq!(again.code, 0, "{}", again.err);
    assert!(again.out.contains("Trouvé : ~/store"), "{}", again.out);
    assert!(again.out.contains("1 entrée"), "{}", again.out);
    assert!(again.err.contains("Chjave est prêt."), "{}", again.err);
}

#[test]
fn add_with_options_asks_nothing() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };

    // A generated password: 20 characters by default.
    let added = sandbox.run(&[
        "add",
        "mindlet/sentry",
        "--user",
        "ops@example.com",
        "--gen",
    ]);
    assert_eq!(added.code, 0, "{}", added.err);
    assert_eq!(added.out, "");
    assert!(
        added
            .err
            .contains("mindlet/sentry added · encrypted for Ada Example"),
        "{}",
        added.err
    );
    let password = sandbox.run(&["show", "mindlet/sentry"]).out;
    assert_eq!(password.trim_end().chars().count(), 20);
    // The password is in no message.
    assert!(!added.err.contains(password.trim_end()));

    // A recipe for the generator.
    let added = sandbox.run(&["add", "perso/impots", "--length", "32", "--no-symbols"]);
    assert_eq!(added.code, 0, "{}", added.err);
    let password = sandbox.run(&["show", "perso/impots"]).out;
    assert_eq!(password.trim_end().len(), 32);
    assert!(password.trim_end().chars().all(char::is_alphanumeric));

    // In French.
    let added = sandbox.run_fr(&["add", "perso/ameli", "--gen"]);
    assert!(
        added
            .err
            .contains("perso/ameli ajouté · chiffré pour Ada Example"),
        "{}",
        added.err
    );

    // The same name twice: refused, nothing overwritten.
    let before = sandbox.run(&["show", "mindlet/sentry"]).out;
    let again = sandbox.run(&["add", "mindlet/sentry", "--gen"]);
    assert_eq!(again.code, 1);
    assert!(again.err.contains("mindlet/sentry already exists."));
    assert_eq!(sandbox.run(&["show", "mindlet/sentry"]).out, before);

    // Without a path there is nothing to ask in a script.
    let nameless = sandbox.run(&["add", "--gen"]);
    assert_eq!(nameless.code, 2);

    // A wrong two-factor address is refused before anything is written.
    let wrong = sandbox.run_with_input(
        &["add", "perso/wrong", "--password-stdin", "--otp-stdin"],
        "hunter2\nnot-an-address\n",
    );
    assert_ne!(wrong.code, 0);
    assert!(!sandbox.path("store/perso/wrong.gpg").exists());
    assert!(!wrong.err.contains("hunter2"));
}

#[test]
fn show_prints_one_field_or_json() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    sandbox.add_github();

    let field = |name: &str| sandbox.run(&["show", "mindlet/github", "--field", name]);
    assert_eq!(field("password").out, format!("{PASSWORD}\n"));
    assert_eq!(field("username").out, "ada@example.com\n");
    assert_eq!(field("url").out, "github.com\n");
    let code = field("otp").out;
    assert_eq!(code.trim_end().len(), 6, "{code}");
    assert!(code.trim_end().chars().all(|c| c.is_ascii_digit()));

    // A field the entry does not have.
    let notes = field("notes");
    assert_eq!(notes.code, 1);
    assert_eq!(notes.out, "");
    // A field that does not exist at all is a badly written command.
    assert_eq!(field("colour").code, 2);
    // The machine names stay English, whatever the language.
    let french = sandbox.run_fr(&["show", "mindlet/github", "--field", "username"]);
    assert_eq!(french.out, "ada@example.com\n");

    // JSON: stable English keys, and no secret unless asked.
    let json = sandbox.run_fr(&["show", "mindlet/github", "--json"]);
    assert_eq!(json.code, 0, "{}", json.err);
    assert!(!json.out.contains(PASSWORD));
    assert!(!json.out.contains("JBSWY3DPEHPK3PXP"));
    let card = json.json();
    assert_eq!(card["path"], "mindlet/github");
    assert_eq!(card["username"], "ada@example.com");
    assert_eq!(card["url"], "github.com");
    assert_eq!(card["otp"], true);
    assert_eq!(card["readers"], serde_json::json!(["Ada Example"]));
    assert!(
        card["modified_at"]
            .as_str()
            .is_some_and(|date| date.len() >= 20)
    );
    assert!(card.get("password").is_none());

    let revealed = sandbox
        .run(&["show", "mindlet/github", "--json", "--reveal"])
        .json();
    assert_eq!(revealed["password"], PASSWORD);
}

#[test]
fn an_unknown_entry_exits_3_with_suggestions() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    sandbox.add_github();

    let missing = sandbox.run(&["show", "mindlet/githb"]);
    assert_eq!(missing.code, 3);
    assert_eq!(missing.out, "");
    assert!(
        missing.err.contains("mindlet/githb does not exist."),
        "{}",
        missing.err
    );
    assert!(missing.err.contains("Did you mean:"), "{}", missing.err);
    assert!(
        missing.err.contains("chjave show mindlet/github"),
        "{}",
        missing.err
    );
    assert!(missing.err.contains("chjave ls mindlet"), "{}", missing.err);

    // The suggestion repeats the command that was typed.
    let missing = sandbox.run_fr(&["otp", "mindlet/githb"]);
    assert_eq!(missing.code, 3);
    assert!(
        missing.err.contains("mindlet/githb n'existe pas."),
        "{}",
        missing.err
    );
    assert!(
        missing.err.contains("Tu voulais peut-être :"),
        "{}",
        missing.err
    );
    assert!(
        missing.err.contains("chjave otp mindlet/github"),
        "{}",
        missing.err
    );

    // Nothing close: no suggestion, still the way to see everything.
    let far = sandbox.run(&["show", "zzz/qqq"]);
    assert_eq!(far.code, 3);
    assert!(!far.err.contains("Did you mean:"));
    assert!(far.err.contains("chjave ls"));
}

#[test]
fn otp_gives_the_code_or_says_there_is_none() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    sandbox.add_github();
    assert_eq!(sandbox.run(&["add", "perso/impots", "--gen"]).code, 0);

    let code = sandbox.run(&["otp", "mindlet/github"]);
    assert_eq!(code.code, 0, "{}", code.err);
    assert_eq!(code.out.trim_end().len(), 6, "{}", code.out);
    assert!(code.out.trim_end().chars().all(|c| c.is_ascii_digit()));

    let json = sandbox.run(&["otp", "mindlet/github", "--json"]).json();
    assert_eq!(json["path"], "mindlet/github");
    assert_eq!(json["code"].as_str().map(str::len), Some(6));
    assert_eq!(json["period"], 30);
    assert!(
        json["expires_in"]
            .as_u64()
            .is_some_and(|left| (1..=30).contains(&left))
    );

    let copied = sandbox.run_fr(&["otp", "mindlet/github", "-c"]);
    assert_eq!(copied.out, "");
    assert!(
        copied.err.contains("code 2FA de mindlet/github copié"),
        "{}",
        copied.err
    );
    let clipboard = fs::read_to_string(sandbox.path("clipboard")).unwrap();
    assert_eq!(clipboard.len(), 6);

    let none = sandbox.run(&["otp", "perso/impots"]);
    assert_eq!(none.code, 1);
    assert_eq!(none.out, "");
    assert!(
        none.err.contains("perso/impots has no 2FA code."),
        "{}",
        none.err
    );
    let none = sandbox.run_fr(&["otp", "perso/impots"]);
    assert!(
        none.err.contains("perso/impots n'a pas de code 2FA."),
        "{}",
        none.err
    );
}

#[test]
fn ls_lists_paths_for_a_pipe_and_json_for_a_script() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    sandbox.add_github();
    for path in ["mindlet/sentry", "perso/impots"] {
        assert_eq!(sandbox.run(&["add", path, "--gen"]).code, 0);
    }

    let all = sandbox.run(&["ls"]);
    assert_eq!(all.code, 0);
    assert_eq!(all.out, "mindlet/github\nmindlet/sentry\nperso/impots\n");
    assert_eq!(
        sandbox.run(&["ls", "mindlet"]).out,
        "mindlet/github\nmindlet/sentry\n"
    );

    // What Chjave learned when it decrypted the entries.
    let json = sandbox.run(&["ls", "--json"]).json();
    let entries = json.as_array().unwrap();
    assert_eq!(entries.len(), 3);
    assert_eq!(entries[0]["path"], "mindlet/github");
    assert_eq!(entries[0]["otp"], true);
    assert_eq!(entries[1]["otp"], false);

    let unknown = sandbox.run_fr(&["ls", "nulle-part"]);
    assert_eq!(unknown.code, 3);
    assert!(unknown.err.contains("nulle-part"), "{}", unknown.err);
}

#[test]
fn gen_makes_a_password_without_storing_it() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };

    // No store is needed. Away from a terminal the password is alone:
    // the grey line that describes it is for a person (it is tested next
    // to the command).
    let made = sandbox.run(&["gen"]);
    assert_eq!(made.code, 0, "{}", made.err);
    assert_eq!(made.out.trim_end().chars().count(), 20);
    assert_eq!(made.err, "");

    let plain = sandbox.run(&["gen", "--length", "32", "--no-symbols"]);
    assert_eq!(plain.out.trim_end().len(), 32);
    assert!(plain.out.trim_end().chars().all(char::is_alphanumeric));

    let pin = sandbox.run_fr(&["gen", "--pin", "6"]);
    assert_eq!(pin.out.trim_end().len(), 6);
    assert!(pin.out.trim_end().chars().all(|c| c.is_ascii_digit()));

    let json = sandbox.run(&["gen", "--json"]).json();
    assert_eq!(json["length"], 20);
    assert_eq!(
        json["password"].as_str().map(|p| p.chars().count()),
        Some(20)
    );
    assert!(
        json["entropy_bits"]
            .as_f64()
            .is_some_and(|bits| bits > 130.0)
    );

    // Copied: nothing on the output, the password in the clipboard only.
    let copied = sandbox.run(&["gen", "-c"]);
    assert_eq!(copied.out, "");
    let clipboard = fs::read_to_string(sandbox.path("clipboard")).unwrap();
    assert_eq!(clipboard.chars().count(), 20);
    assert!(!copied.err.contains(&clipboard));

    // The word family is not built: said as an unknown option.
    assert_eq!(sandbox.run(&["gen", "--words", "6"]).code, 2);
    // A PIN has no length of letters.
    assert_eq!(sandbox.run(&["gen", "--pin", "4", "--length", "8"]).code, 2);
}

#[test]
fn status_and_sync_talk_to_the_remote() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    sandbox.add_github();
    let store = sandbox.path("store");

    // No remote yet: status says so, sync cannot work.
    let status = sandbox.run(&["status", "--json"]).json();
    assert_eq!(status["remote"], Value::Null);
    assert_eq!(status["store"]["entries"], 1);
    assert_eq!(status["key"]["fingerprint"], sandbox.key.as_str());
    assert_eq!(sandbox.run(&["sync"]).code, 5);

    let remote = sandbox.add_remote();
    let status = sandbox.run_fr(&["status"]);
    assert_eq!(status.code, 0, "{}", status.err);
    assert!(status.out.contains("coffre"), "{}", status.out);
    assert!(status.out.contains("1 entrée"), "{}", status.out);
    assert!(status.out.contains("à jour"), "{}", status.out);

    // Someone else adds an entry from another copy of the store.
    let other = sandbox.path("other");
    let cloned = sandbox
        .isolated("git")
        .args(["clone", "--quiet"])
        .arg(&remote)
        .arg(&other)
        .output()
        .unwrap();
    assert!(cloned.status.success());
    fs::copy(
        other.join("mindlet/github.gpg"),
        other.join("mindlet/gitlab.gpg"),
    )
    .unwrap();
    sandbox.git(&other, &["add", "--all"]);
    sandbox.git(
        &other,
        &[
            "commit",
            "--quiet",
            "--no-gpg-sign",
            "--message",
            "Add mindlet/gitlab",
        ],
    );
    sandbox.git(&other, &["push", "--quiet"]);

    // `add` syncs by itself: the new entry leaves, the other one arrives.
    let added = sandbox.run(&["add", "perso/impots", "--gen"]);
    assert_eq!(added.code, 0, "{}", added.err);
    assert!(added.err.contains("· sent"), "{}", added.err);
    assert!(store.join("mindlet/gitlab.gpg").exists());
    let on_remote = sandbox.git(&remote, &["log", "--format=%s", "main"]);
    assert!(on_remote.contains("Add perso/impots"), "{on_remote}");

    // One more change elsewhere, received by `sync` this time.
    fs::remove_file(other.join("mindlet/gitlab.gpg")).unwrap();
    sandbox.git(&other, &["pull", "--quiet"]);
    sandbox.git(&other, &["add", "--all"]);
    sandbox.git(
        &other,
        &[
            "commit",
            "--quiet",
            "--no-gpg-sign",
            "--message",
            "Remove mindlet/gitlab",
        ],
    );
    sandbox.git(&other, &["push", "--quiet"]);

    let report = sandbox.run(&["sync", "--json"]);
    assert_eq!(report.code, 0, "{}", report.err);
    let report = report.json();
    assert_eq!(report["received"].as_array().map(Vec::len), Some(1));
    assert_eq!(report["received"][0]["message"], "Remove mindlet/gitlab");
    assert_eq!(report["sent"].as_array().map(Vec::len), Some(0));
    assert!(!store.join("mindlet/gitlab.gpg").exists());

    // Nothing left to exchange.
    let quiet = sandbox.run_fr(&["sync"]);
    assert_eq!(quiet.code, 0, "{}", quiet.err);
    assert!(quiet.err.contains("À jour · 2 entrées"), "{}", quiet.err);
    let status = sandbox.run(&["status", "--json"]).json();
    assert_eq!(status["ahead"], 0);
    assert_eq!(status["behind"], 0);
    assert_eq!(status["branch"], "main");
}

#[test]
fn offline_is_a_warning_after_add_and_exit_5_for_sync() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    sandbox.add_github();
    sandbox.add_remote();
    // Nothing listens on port 1: the remote is unreachable, at once.
    sandbox.git(
        &sandbox.path("store"),
        &[
            "remote",
            "set-url",
            "origin",
            "http://127.0.0.1:1/store.git",
        ],
    );

    // The entry is saved; not being able to send it is only a warning.
    let added = sandbox.run(&["add", "perso/impots", "--gen"]);
    assert_eq!(added.code, 0, "{}", added.err);
    assert!(added.err.contains("perso/impots added"), "{}", added.err);
    assert!(!added.err.contains("· sent"), "{}", added.err);
    assert!(
        added
            .err
            .contains("Not sent yet: 127.0.0.1 is not answering. 1 change to send."),
        "{}",
        added.err
    );
    assert!(sandbox.path("store/perso/impots.gpg").exists());

    let added = sandbox.run_fr(&["add", "perso/ameli", "--gen"]);
    assert_eq!(added.code, 0, "{}", added.err);
    assert!(
        added
            .err
            .contains("Pas encore envoyé : 127.0.0.1 ne répond pas. 2 changements à envoyer."),
        "{}",
        added.err
    );

    // Asked for explicitly, the sync fails with its own number.
    let sync = sandbox.run_fr(&["sync"]);
    assert_eq!(sync.code, 5);
    assert!(
        sync.err.contains("Je n'arrive pas à joindre 127.0.0.1."),
        "{}",
        sync.err
    );
    assert!(sync.err.contains("Rien n'est perdu"), "{}", sync.err);

    // Reading still works, and status knows what waits.
    assert_eq!(
        sandbox.run(&["show", "mindlet/github"]).out,
        format!("{PASSWORD}\n")
    );
    let status = sandbox.run(&["status", "--json"]).json();
    assert_eq!(status["ahead"], 2);
    assert_eq!(status["unsent"].as_array().map(Vec::len), Some(2));
    let status = sandbox.run_fr(&["status"]);
    assert!(status.out.contains("2 à envoyer"), "{}", status.out);
    assert!(status.out.contains("perso/impots"), "{}", status.out);
}

#[test]
fn a_copy_is_cleared_unless_something_else_was_copied() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    sandbox.add_github();
    let clipboard = sandbox.path("clipboard");
    let copy = || {
        let run = finish(
            sandbox
                .chjave()
                .env("CHJAVE_CLIP_TIME", "1")
                .args(["show", "mindlet/github", "-c"]),
            None,
        );
        assert_eq!(run.code, 0, "{}", run.err);
        run
    };
    let wait_for = |wanted: &str| {
        let deadline = Instant::now() + Duration::from_secs(10);
        while Instant::now() < deadline {
            if fs::read_to_string(&clipboard).unwrap_or_default() == wanted {
                return true;
            }
            thread::sleep(Duration::from_millis(100));
        }
        false
    };

    // The password is copied, not printed, and the line says for how long.
    let run = copy();
    assert_eq!(run.out, "");
    assert!(
        run.err
            .contains("mindlet/github copied · cleared from the clipboard in 1 s"),
        "{}",
        run.err
    );
    assert!(!run.err.contains(PASSWORD));
    assert_eq!(fs::read_to_string(&clipboard).unwrap(), PASSWORD);
    // The command came back at once; the clearing happens behind.
    assert!(wait_for(""), "the clipboard was not cleared");

    // Something else copied meanwhile is left alone.
    copy();
    fs::write(&clipboard, "something else").unwrap();
    thread::sleep(Duration::from_millis(2500));
    assert_eq!(fs::read_to_string(&clipboard).unwrap(), "something else");
}

#[test]
fn copying_and_showing_are_remembered_as_usage() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    sandbox.add_github();
    assert_eq!(sandbox.run(&["show", "mindlet/github", "-c"]).code, 0);

    let usage: Value =
        serde_json::from_str(&fs::read_to_string(sandbox.path("data/usage.json")).unwrap())
            .unwrap();
    let record = &usage["mindlet/github"];
    assert_eq!(record["has_otp"], true);
    assert!(record["count"].as_u64().is_some_and(|count| count >= 1));
    // Usage notes never hold a secret.
    assert!(!usage.to_string().contains(PASSWORD));
}

#[test]
fn nothing_is_decorated_away_from_a_terminal() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    sandbox.add_github();

    let commands: [&[&str]; 9] = [
        &["--help"],
        &["help", "codes"],
        &["ls"],
        &["status"],
        &["doctor"],
        &["show", "mindlet/github", "--reveal"],
        &["show", "mindlet/nothing"],
        &["otp", "mindlet/github"],
        &["gen"],
    ];
    for arguments in commands {
        let run = sandbox.run(arguments);
        assert!(!has_escape(&run.out), "{arguments:?}: {:?}", run.out);
        assert!(!has_escape(&run.err), "{arguments:?}: {:?}", run.err);
        // NO_COLOR and --no-color change nothing more.
        let quiet = finish(sandbox.chjave().env("NO_COLOR", "1").args(arguments), None);
        assert!(
            !has_escape(&quiet.out) && !has_escape(&quiet.err),
            "{arguments:?}"
        );
        let mut flagged = arguments.to_vec();
        flagged.push("--no-color");
        let flagged = sandbox.run(&flagged);
        assert!(
            !has_escape(&flagged.out) && !has_escape(&flagged.err),
            "{arguments:?}"
        );
    }
}

#[test]
fn help_starts_with_examples_and_wrong_commands_exit_2() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };

    let help = sandbox.run(&["--help"]);
    assert_eq!(help.code, 0);
    assert_eq!(help.err, "");
    let lines: Vec<&str> = help.out.lines().collect();
    assert_eq!(
        lines[0],
        "Chjave · your passwords in the terminal. An interface for pass."
    );
    assert_eq!(lines[2], "Examples");
    assert!(lines[3].starts_with("  chjave "), "{}", lines[3]);
    assert!(help.out.contains("  read            show  otp  ls"));

    let help = sandbox.run_fr(&["--help"]);
    assert!(help.out.contains("Exemples"));
    assert!(help.out.contains("  lire            show  otp  ls"));
    assert!(
        help.out
            .contains("      --json        sortie JSON, pour les scripts")
    );
    // `chjave help` says the same thing.
    assert_eq!(sandbox.run_fr(&["help"]).out, help.out);

    // The help of one command: translated, examples first.
    let show = sandbox.run_fr(&["show", "--help"]);
    assert_eq!(show.code, 0);
    assert!(show.out.starts_with("Voir une entrée."), "{}", show.out);
    assert!(show.out.contains("--reveal"));
    assert_eq!(sandbox.run_fr(&["help", "show"]).out, show.out);

    let codes = sandbox.run_fr(&["help", "codes"]);
    assert!(
        codes.out.contains("  3     entrée introuvable"),
        "{}",
        codes.out
    );
    assert!(
        codes.out.contains("  130   interrompu par ctrl-c"),
        "{}",
        codes.out
    );

    assert_eq!(
        sandbox.run(&["--version"]).out,
        format!("chjave {}\n", env!("CARGO_PKG_VERSION"))
    );

    // Badly written commands: 2, with the reason on the error output.
    for arguments in [
        &["show"][..],
        &["show", "x", "--nope"],
        &["show", "x", "--field", "nope"],
        &["help", "nope"],
    ] {
        let wrong = sandbox.run(arguments);
        assert_eq!(wrong.code, 2, "{arguments:?}");
        assert_eq!(wrong.out, "", "{arguments:?}");
        assert!(
            wrong.err.contains("chjave --help"),
            "{arguments:?}: {}",
            wrong.err
        );
    }

    // Bare `chjave` in a script: nobody can choose, so it explains.
    let bare = sandbox.run_fr(&[]);
    assert_eq!(bare.code, 2);
    assert_eq!(bare.out, "");
    assert!(bare.err.contains("chjave show <chemin>"), "{}", bare.err);
}

#[test]
fn doctor_and_missing_things_have_their_own_exit_codes() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };

    // No store yet.
    let missing = sandbox.run(&["show", "mindlet/github"]);
    assert_eq!(missing.code, 1);
    assert!(missing.err.contains("chjave init"), "{}", missing.err);

    assert_eq!(sandbox.run(&["init"]).code, 0);
    sandbox.add_github();

    // A healthy store: a missing remote is something to look at, not an
    // error.
    let doctor = sandbox.run(&["doctor", "--json"]);
    assert_eq!(doctor.code, 0, "{}", doctor.err);
    let checks = doctor.json();
    let ids: Vec<&str> = checks["checks"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|check| check["id"].as_str())
        .collect();
    assert_eq!(ids, ["gpg", "key", "store", "remote", "clipboard"]);
    assert_eq!(checks["checks"][1]["status"], "ok");
    assert_eq!(checks["checks"][3]["status"], "warning");
    let doctor = sandbox.run_fr(&["doctor"]);
    assert!(
        doctor.out.contains("1 à regarder · 4 en ordre"),
        "{}",
        doctor.out
    );

    // The same store, on a machine that does not have the key.
    let empty_home = sandbox.path("gnupg-empty");
    fs::create_dir_all(&empty_home).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&empty_home, fs::Permissions::from_mode(0o700)).unwrap();
    }
    let without_key = |arguments: &[&str]| {
        finish(
            sandbox
                .chjave()
                .env("GNUPGHOME", &empty_home)
                .args(arguments),
            None,
        )
    };
    let locked_out = without_key(&["show", "mindlet/github"]);
    assert_eq!(locked_out.code, 4, "{}", locked_out.err);
    assert_eq!(locked_out.out, "");
    let doctor = without_key(&["doctor"]);
    assert_eq!(doctor.code, 1, "{}", doctor.out);
    assert!(doctor.out.contains("1 to repair"), "{}", doctor.out);
    let _ = Command::new("gpgconf")
        .arg("--homedir")
        .arg(&empty_home)
        .args(["--kill", "all"])
        .stderr(Stdio::null())
        .status();
}

#[test]
fn init_brings_a_store_from_a_remote() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    sandbox.add_github();
    let remote = sandbox.add_remote();

    // A second machine: same key, no store yet.
    let second_store = sandbox.path("second/store");
    let on_second = |arguments: &[&str]| {
        finish(
            sandbox
                .chjave()
                .env("PASSWORD_STORE_DIR", &second_store)
                .env("CHJAVE_DATA_DIR", sandbox.path("second/data"))
                .args(arguments),
            None,
        )
    };
    let init = on_second(&["init", "--clone", remote.to_str().unwrap()]);
    assert_eq!(init.code, 0, "{}{}", init.out, init.err);
    assert!(init.out.contains("Store copied from"), "{}", init.out);
    assert_eq!(
        on_second(&["show", "mindlet/github"]).out,
        format!("{PASSWORD}\n")
    );

    // Never on top of a store that is already there.
    let again = on_second(&["init", "--clone", remote.to_str().unwrap()]);
    assert_eq!(again.code, 1);
    assert!(again.err.contains("nothing was copied"), "{}", again.err);
}

impl Sandbox {
    /// `chjave` started from `folder`, where `run` looks for `.env.chjave`.
    fn run_in(&self, folder: &Path, arguments: &[&str]) -> Run {
        finish(self.chjave().current_dir(folder).args(arguments), None)
    }

    /// Adds a secret for developers.
    fn add_dev(&self, path: &str, value: &str, options: &[&str]) {
        let mut arguments = vec!["add", path, "--password-stdin"];
        arguments.extend_from_slice(options);
        let added = self.run_with_input(&arguments, &format!("{value}\n"));
        assert_eq!(added.code, 0, "{}", added.err);
    }

    /// A project folder with this `.env.chjave`.
    fn project(&self, env_file: &str) -> PathBuf {
        let folder = self.path("project");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join(".env.chjave"), env_file).unwrap();
        folder
    }
}

#[test]
fn a_secret_for_developers_has_its_variable_and_expiry() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    sandbox.add_dev(
        "mindlet/dev/stripe-test",
        "sk_test_123",
        &["--env", "STRIPE_SECRET_KEY", "--expires", "2027-03-01"],
    );
    let field = |name: &str| sandbox.run(&["show", "mindlet/dev/stripe-test", "--field", name]);
    assert_eq!(field("env").out, "STRIPE_SECRET_KEY\n");
    assert_eq!(field("expires").out, "2027-03-01\n");
    let card = sandbox
        .run(&["show", "mindlet/dev/stripe-test", "--json"])
        .json();
    assert_eq!(card["env"], "STRIPE_SECRET_KEY");
    assert_eq!(card["expires"], "2027-03-01");

    // `pass` reads the same file: the value first, then the two lines.
    let usage = fs::read_to_string(sandbox.path("data/usage.json")).unwrap();
    assert!(usage.contains("STRIPE_SECRET_KEY") && !usage.contains("sk_test_123"));

    // A name a shell would refuse, a date nobody can count: refused
    // before anything is written.
    let bad = sandbox.run_with_input(
        &[
            "add",
            "mindlet/dev/x",
            "--password-stdin",
            "--env",
            "MY-KEY",
        ],
        "v\n",
    );
    assert_eq!(bad.code, 2, "{}", bad.err);
    let bad = sandbox.run_with_input(
        &[
            "add",
            "mindlet/dev/x",
            "--password-stdin",
            "--expires",
            "march",
        ],
        "v\n",
    );
    assert_eq!(bad.code, 2, "{}", bad.err);
    assert_eq!(sandbox.run(&["show", "mindlet/dev/x"]).code, 3);
}

#[test]
fn status_says_which_keys_to_renew() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    sandbox.add_dev("aurore/dev/later", "a", &["--expires", "2099-01-01"]);
    let quiet = sandbox.run(&["status"]);
    assert!(!quiet.out.contains("aurore"), "{}", quiet.out);
    assert_eq!(
        sandbox.run(&["status", "--json"]).json()["expiring"],
        Value::Array(Vec::new())
    );

    sandbox.add_dev(
        "aurore/dev/stripe",
        "sk_live_1",
        &["--env", "STRIPE_KEY", "--expires", "2001-01-01"],
    );
    sandbox.add_dev("aurore/dev/old", "b", &["--expires", "2000-01-01"]);
    let status = sandbox.run_fr(&["status"]);
    assert_eq!(status.code, 0, "{}", status.err);
    let (old, stripe) = (
        status.out.find("aurore/dev/old").unwrap(),
        status.out.find("aurore/dev/stripe").unwrap(),
    );
    assert!(old < stripe, "{}", status.out);
    assert!(status.out.contains("2 clés ont expiré"), "{}", status.out);
    let expiring = &sandbox.run(&["status", "--json"]).json()["expiring"];
    assert_eq!(expiring[1]["path"], "aurore/dev/stripe");
    assert_eq!(expiring[1]["env"], "STRIPE_KEY");
    assert_eq!(expiring[1]["expires"], "2001-01-01");
    assert!(expiring[1]["days_left"].as_i64().unwrap() < -8000);

    // An entry that is gone needs no renewing.
    fs::remove_file(sandbox.path("store/aurore/dev/old.gpg")).unwrap();
    let status = sandbox.run(&["status"]);
    assert!(status.out.contains("1 key expired"), "{}", status.out);
    assert!(!status.out.contains("dev/old"), "{}", status.out);
}

#[test]
fn run_gives_the_secrets_to_the_program_alone() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    sandbox.add_github();
    sandbox.add_dev(
        "mindlet/dev/stripe-test",
        "sk_test_123",
        &["--env", "STRIPE_SECRET_KEY"],
    );
    let project = sandbox.project(
        "# the shop\n\
         STRIPE_SECRET_KEY=chjave://mindlet/dev/stripe-test\n\
         GITHUB_USER=chjave://mindlet/github#username\n\
         MODE=test # not a secret\n",
    );

    let run = sandbox.run_in(
        &project,
        &[
            "run",
            "--",
            "sh",
            "-c",
            "echo \"$STRIPE_SECRET_KEY $GITHUB_USER $MODE\"; exit 7",
        ],
    );
    assert_eq!(run.out, "sk_test_123 ada@example.com test\n", "{}", run.err);
    // The exit code is the program's.
    assert_eq!(run.code, 7);
    // Chjave itself says no value.
    assert!(!run.err.contains("sk_test_123"), "{}", run.err);

    // `env`: export lines in a pipe, masked values in JSON.
    let env = sandbox.run_in(&project, &["env"]);
    assert_eq!(env.code, 0, "{}", env.err);
    assert!(env.out.contains("export STRIPE_SECRET_KEY='sk_test_123'\n"));
    assert!(env.out.contains("export MODE='test'\n"));
    let json = sandbox.run_in(&project, &["env", "--json"]).json();
    assert_eq!(json[0]["name"], "STRIPE_SECRET_KEY");
    assert_eq!(json[0]["path"], "mindlet/dev/stripe-test");
    assert!(json[0].get("value").is_none());
    assert_eq!(json[2]["value"], "test");

    // `--with` reads the variable from the entry itself, and skips the
    // entries of the folder that have none.
    sandbox.add_dev("mindlet/dev/notes", "nothing", &[]);
    let with = sandbox.run(&[
        "run",
        "--with",
        "mindlet/dev",
        "--",
        "sh",
        "-c",
        "echo \"$STRIPE_SECRET_KEY\"",
    ]);
    assert_eq!(with.out, "sk_test_123\n", "{}", with.err);
    assert!(with.err.contains("mindlet/dev/notes"), "{}", with.err);
    // Named alone, an entry without variable is an error.
    let alone = sandbox.run(&["run", "--with", "mindlet/github", "--", "true"]);
    assert_eq!(alone.code, 1, "{}", alone.err);
    assert!(alone.err.contains("env:"), "{}", alone.err);
}

#[test]
fn a_key_file_lives_as_long_as_the_program() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    let key = "-----BEGIN PRIVATE KEY-----\nMIGTAgEAMBMG\nurl: not a field here\n-----END PRIVATE KEY-----\n";
    fs::write(sandbox.path("AuthKey.p8"), key).unwrap();
    let added = sandbox.run(&[
        "add",
        "mindlet/dev/apple-asc",
        "--from-file",
        sandbox.path("AuthKey.p8").to_str().unwrap(),
    ]);
    assert_eq!(added.code, 0, "{}", added.err);
    let project = sandbox.project("KEY_PATH=chjave://mindlet/dev/apple-asc?file=AuthKey.p8\n");

    let run = sandbox.run_in(
        &project,
        &[
            "run",
            "--",
            "sh",
            "-c",
            "echo \"$KEY_PATH\"; cat \"$KEY_PATH\"",
        ],
    );
    assert_eq!(run.code, 0, "{}", run.err);
    let mut lines = run.out.lines();
    let path = PathBuf::from(lines.next().unwrap());
    assert!(path.ends_with("KEY_PATH/AuthKey.p8"), "{path:?}");
    // Byte for byte: no line moved, nothing added.
    assert_eq!(run.out, format!("{}\n{key}", path.display()));
    assert!(lines.next().is_some());
    assert!(!path.exists(), "the key file was left behind");
    assert!(!path.parent().unwrap().parent().unwrap().exists());

    // A shell would keep the file forever: `env` refuses it.
    let env = sandbox.run_in(&project, &["env"]);
    assert_eq!(env.code, 1);
    assert!(env.err.contains("chjave run"), "{}", env.err);
}

#[test]
fn a_value_can_be_made_of_others() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    // A password that looks like everything a shell or a template reads.
    let hostile = "a${HOME}$(touch pwned)`touch pwned`'\"\\#";
    sandbox.add_dev("aurore/dev/postgres", hostile, &[]);
    sandbox.add_dev("aurore/prod/stripe", "sk_live_1", &[]);
    let project = sandbox.project(
        "DB_PASSWORD=chjave://aurore/dev/postgres\n\
         DB_HOST=${DB_HOST:-localhost}\n\
         DATABASE_URL=postgres://app:${DB_PASSWORD}@${DB_HOST}/app\n\
         STRIPE_KEY=chjave://aurore/${STAGE}/stripe\n\
         PRICE='${DB_PASSWORD} costs $5'\n",
    );
    let print = [
        "sh",
        "-c",
        "printf '%s\\n' \"$DATABASE_URL\" \"$STRIPE_KEY\" \"$PRICE\"",
    ];
    let run = finish(
        sandbox
            .chjave()
            .current_dir(&project)
            .env("STAGE", "prod")
            .args(["run", "--"])
            .args(print),
        None,
    );
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(
        run.out,
        format!("postgres://app:{hostile}@localhost/app\nsk_live_1\n${{DB_PASSWORD}} costs $5\n")
    );
    assert!(!project.join("pwned").exists());

    // What holds a secret, or comes from the environment, is masked: the
    // line of the file is shown instead.
    let json = finish(
        sandbox
            .chjave()
            .current_dir(&project)
            .env("STAGE", "prod")
            .env("DB_HOST", "db.internal")
            .args(["env", "--json"]),
        None,
    );
    assert!(!json.out.contains("touch pwned"), "{}", json.out);
    assert!(!json.out.contains("db.internal"), "{}", json.out);
    let json = json.json();
    assert_eq!(
        json[2]["template"],
        "postgres://app:${DB_PASSWORD}@${DB_HOST}/app"
    );
    assert!(json[1].get("value").is_none());
    assert_eq!(json[3]["path"], "aurore/prod/stripe");

    // STAGE is not set: the variable is named, with its line.
    let missing = sandbox.run_in(&project, &["run", "--", "true"]);
    assert_eq!(missing.code, 2, "{}", missing.err);
    assert!(
        missing.err.contains("STRIPE_KEY needs STAGE") && missing.err.contains("line 4"),
        "{}",
        missing.err
    );
    // An entry that does not exist: named as the file writes it, never
    // with what the environment holds.
    let absent = finish(
        sandbox
            .chjave()
            .current_dir(&project)
            .env("STAGE", "s3cret")
            .args(["run", "--", "true"]),
        None,
    );
    assert_eq!(absent.code, 3, "{}", absent.err);
    assert!(
        absent.err.contains("aurore/${STAGE}/stripe"),
        "{}",
        absent.err
    );
    assert!(!absent.err.contains("s3cret"), "{}", absent.err);

    // Two lines that wait for each other.
    fs::write(project.join(".env.chjave"), "A=${B}\nB=${A}\n").unwrap();
    let below = sandbox.run_in(&project, &["env"]);
    assert_eq!(below.code, 2, "{}", below.err);
    assert!(
        below.err.contains("set below it on line 2"),
        "{}",
        below.err
    );
}

/// Every file under `folder` that holds `text`.
fn files_with(folder: &Path, text: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for item in fs::read_dir(folder).unwrap().flatten() {
        let path = item.path();
        if path.is_dir() {
            found.extend(files_with(&path, text));
        } else if fs::read(&path).is_ok_and(|bytes| {
            bytes
                .windows(text.len())
                .any(|window| window == text.as_bytes())
        }) {
            found.push(path);
        }
    }
    found
}

/// direnv is not needed: two functions stand in for those of its library,
/// as it calls them, and the hook is read by bash as direnv reads it. zsh
/// is there for `eval "$(chjave env)"`, which prints the same lines.
#[test]
fn a_shell_gets_hostile_values_whole_and_runs_none() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    let line = "'; touch pwned; '\"$(touch pwned)`touch pwned`${HOME}\\";
    let text = format!("{line}\n-n * ~ !! é\t\r\n)\nEOF\n{line}\n\n");
    fs::write(sandbox.path("hostile"), &text).unwrap();
    let file = sandbox.path("hostile");
    let added = sandbox.run(&[
        "add",
        "aurore/dev/text",
        "--from-file",
        file.to_str().unwrap(),
    ]);
    assert_eq!(added.code, 0, "{}", added.err);
    fs::remove_file(file).unwrap();
    sandbox.add_dev("aurore/dev/line", line, &[]);
    let project = sandbox.project(
        "TEXT=chjave://aurore/dev/text#all\n\
         LINE=chjave://aurore/dev/line\n\
         BOTH=<${LINE}|${TEXT}>\n\
         ENV=production\n",
    );
    fs::write(project.join(".envrc"), "use chjave\n").unwrap();
    fs::create_dir(sandbox.path("tmp")).unwrap();

    let program = Path::new(env!("CARGO_BIN_EXE_chjave")).parent().unwrap();
    let path = std::env::join_paths(std::iter::once(program.to_path_buf()).chain(
        std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()),
    ))
    .unwrap();
    // The end of `use` in direnv: what it returns is what the .envrc says.
    let direnv = "watch_file() { printf 'watched %s\\n' \"$@\"; }\n\
                  use() { local cmd=$1; shift; \"use_$cmd\" \"$@\"; }\n\
                  eval \"$(chjave hook direnv)\"\n\
                  . ./.envrc || exit 9\n";
    let plain = "eval \"$(chjave env)\" || exit 9\n";
    let print = "printf '%s' \"$BOTH\"; [ \"$ENV\" = production ]";
    for (shell, options, start) in [
        ("bash", "--norc", direnv),
        ("bash", "--norc", plain),
        ("zsh", "-f", plain),
    ] {
        if !installed(shell) {
            continue;
        }
        let run = |then: &str| {
            finish(
                sandbox
                    .isolated(shell)
                    .current_dir(&project)
                    .env("PATH", &path)
                    .env("TMPDIR", sandbox.path("tmp"))
                    .args([options, "-c", &format!("{start}{then}")]),
                None,
            )
        };
        let loaded = run(print);
        assert_eq!(loaded.code, 0, "{shell}: {}", loaded.err);
        let watched = if start == direnv {
            "watched .env.chjave\n"
        } else {
            ""
        };
        assert_eq!(loaded.out, format!("{watched}<{line}|{text}>"), "{shell}");
        assert!(!project.join("pwned").exists(), "{shell} ran a value");
        assert_eq!(loaded.err, "", "{shell}");
    }
    // Nothing in clear was left on the disk, temporary folder included.
    let clear = files_with(sandbox.folder.path(), "touch pwned");
    assert!(clear.is_empty(), "{clear:?}");

    // A problem: the .envrc fails, and nothing is loaded.
    fs::write(project.join(".env.chjave"), "A=1\nB=chjave://aurore/nope\n").unwrap();
    let failed = finish(
        sandbox
            .isolated("bash")
            .current_dir(&project)
            .env("PATH", &path)
            .args(["--norc", "-c", &format!("{direnv}echo loaded")]),
        None,
    );
    assert_eq!(failed.code, 9, "{}", failed.err);
    assert!(!failed.out.contains("loaded"), "{}", failed.out);
    assert!(failed.err.contains("aurore/nope"), "{}", failed.err);
}

#[test]
fn a_project_file_never_gives_a_shell_a_command() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    for line in [
        "PROMPT_COMMAND=touch pwned",
        "BASH_ENV=./setup.sh",
        "PS1='$(touch pwned) '",
        "OPTIND='a[$(touch pwned)]'",
    ] {
        let project = sandbox.project(&format!("{line}\n"));
        let refused = sandbox.run_in(&project, &["env"]);
        assert_eq!((refused.code, refused.out.as_str()), (1, ""), "{line}");
        assert!(!refused.err.contains("pwned"), "{}", refused.err);
        // One program can still have it.
        assert_eq!(sandbox.run_in(&project, &["run", "--", "true"]).code, 0);
    }
}

#[test]
fn run_explains_what_is_wrong() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    // No .env.chjave and no --with.
    let empty = sandbox.path("empty");
    fs::create_dir_all(&empty).unwrap();
    let nothing = sandbox.run_in(&empty, &["run", "--", "true"]);
    assert_eq!(nothing.code, 1, "{}", nothing.err);
    assert!(nothing.err.contains(".env.chjave"), "{}", nothing.err);

    // A wrong line says where it is.
    let project = sandbox.project("A=1\nB=chjave://mindlet/x#pwd\n");
    let wrong = sandbox.run_in(&project, &["run", "--", "true"]);
    assert_eq!(wrong.code, 2, "{}", wrong.err);
    assert!(wrong.err.contains("line 2"), "{}", wrong.err);

    // An entry that does not exist.
    fs::write(project.join(".env.chjave"), "B=chjave://mindlet/nope\n").unwrap();
    let missing = sandbox.run_in(&project, &["run", "--", "true"]);
    assert_eq!(missing.code, 3, "{}", missing.err);
    assert!(missing.err.contains("mindlet/nope"), "{}", missing.err);

    // A program that does not exist: 127, as a shell says.
    fs::write(project.join(".env.chjave"), "A=1\n").unwrap();
    let absent = sandbox.run_in(&project, &["run", "--", "no-such-program-here"]);
    assert_eq!(absent.code, 127, "{}", absent.err);
}

/// The answers of `chjave mcp` to `messages`, one JSON-RPC message per line.
fn mcp(sandbox: &Sandbox, messages: &[Value]) -> Vec<Value> {
    let input: String = messages
        .iter()
        .map(|message| format!("{message}\n"))
        .collect();
    let run = sandbox.run_with_input(&["mcp"], &input);
    assert_eq!(run.code, 0, "{}", run.err);
    run.out
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn tool(id: u64, name: &str, arguments: Value) -> Value {
    serde_json::json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call",
        "params": { "name": name, "arguments": arguments } })
}

#[test]
fn mcp_works_on_the_store_and_never_gives_a_secret() {
    use serde_json::json;
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    sandbox.add_github();
    let replies = mcp(
        &sandbox,
        &[
            json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize",
                "params": { "protocolVersion": "2025-06-18", "capabilities": {},
                    "clientInfo": { "name": "test", "version": "1" } } }),
            json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
            json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }),
            tool(2, "get_entry", json!({ "path": "mindlet/github" })),
            tool(
                3,
                "update_entry",
                json!({ "path": "mindlet/github", "append_notes": "Second line.", "new_password": true }),
            ),
            tool(
                4,
                "create_entry",
                json!({ "path": "dev/sentry", "env": "sentry_token", "expires": "2027-03-01" }),
            ),
            tool(
                5,
                "copy_to_clipboard",
                json!({ "path": "mindlet/github", "field": "username" }),
            ),
            tool(
                6,
                "move_entry",
                json!({ "from": "dev/sentry", "to": "dev/sentry-prod" }),
            ),
            tool(7, "delete_entry", json!({ "path": "dev/sentry-prod" })),
            tool(8, "get_entry", json!({ "path": "web/nothing" })),
        ],
    );
    // The notification has no answer: one reply per question.
    assert_eq!(replies.len(), 9);
    assert_eq!(replies[0]["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(replies[1]["result"]["tools"].as_array().unwrap().len(), 10);
    let result = |index: usize| &replies[index]["result"]["structuredContent"];
    assert_eq!(result(2)["username"], "ada@example.com");
    assert_eq!(result(2)["has_password"], true);
    assert_eq!(result(3)["changed"], json!(["password", "notes"]));
    assert_eq!(result(4)["password_length"], 24);
    assert_eq!(result(5)["copied"], true);
    assert_eq!(
        fs::read_to_string(sandbox.path("clipboard")).unwrap(),
        "ada@example.com"
    );
    assert_eq!(result(7)["deleted"], true);
    assert_eq!(replies[8]["result"]["isError"], true);

    // No reply carries a password, the old one or a new one.
    let all = serde_json::to_string(&replies).unwrap();
    assert!(!all.contains(PASSWORD));
    // Away from a terminal, `show` prints the password alone.
    let shown = sandbox.run(&["show", "mindlet/github"]).out;
    let new_password = shown.trim_end();
    assert_eq!(new_password.chars().count(), 24);
    assert_ne!(new_password, PASSWORD);
    assert!(!all.contains(new_password));
    assert_eq!(
        sandbox
            .run(&["show", "mindlet/github", "--field", "notes"])
            .out,
        "Second line.\n"
    );
}
