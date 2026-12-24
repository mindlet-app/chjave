//! `chjave` as a browser starts it, on a throwaway store.
//!
//! Like the tests of `cli.rs`: a temporary folder with its own key, store
//! and home, and an environment that knows nothing else. The tests need
//! `gpg`; without it they say so and pass.

use std::fs;
use std::io::Write;
#[cfg(target_os = "macos")]
use std::path::Path;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use serde_json::{Value, json};

const CALLER: &str = "chrome-extension://niekkmbbhhipcjobfahcnhfgngnclook/";
const PASSWORD: &str = "correct horse battery";
const OTP_SECRET: &str = "JBSWY3DPEHPK3PXP";

struct Sandbox {
    folder: tempfile::TempDir,
}

impl Sandbox {
    fn new() -> Option<Self> {
        let gpg = Command::new("gpg").arg("--version").output();
        if gpg.is_err() {
            eprintln!("skipped: gpg is needed");
            return None;
        }
        let sandbox = Self {
            folder: tempfile::tempdir().unwrap(),
        };
        let gnupg = sandbox.path("gnupg");
        fs::create_dir_all(&gnupg).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&gnupg, fs::Permissions::from_mode(0o700)).unwrap();
        }
        let made = sandbox
            .isolated("gpg")
            .args(["--batch", "--pinentry-mode", "loopback", "--passphrase", ""])
            .args(["--quick-generate-key", "Ada Example <ada@example.com>"])
            .args(["default", "default", "never"])
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert!(made.status.success(), "{}", text(&made.stderr));
        let init = sandbox.chjave(&["init", "--no-git"], "");
        assert!(init.status.success(), "{}", text(&init.stderr));
        Some(sandbox)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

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
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("LC_ALL", "en_US.UTF-8");
        command
    }

    fn chjave(&self, arguments: &[&str], input: &str) -> Output {
        let mut command = self.isolated(env!("CARGO_BIN_EXE_chjave"));
        run(command.args(arguments), input.as_bytes())
    }

    /// Writes an entry as a person would have it, lines and all.
    fn add(&self, path: &str, text: &str) {
        let file = self.path("entry.txt");
        fs::write(&file, text).unwrap();
        let added = self.chjave(&["add", path, "--from-file", file.to_str().unwrap()], "");
        assert!(added.status.success(), "{}", self::text(&added.stderr));
        fs::remove_file(file).unwrap();
        // Learned while adding: these tests start from a Mac that knows
        // nothing yet.
        let _ = fs::remove_file(self.path("data/usage.json"));
    }

    fn ask(&self, question: Value) -> Value {
        self.ask_with(&mut self.isolated(env!("CARGO_BIN_EXE_chjave")), question)
    }

    fn ask_with(&self, command: &mut Command, question: Value) -> Value {
        let output = run(
            command.arg(CALLER),
            &framed(question.to_string().as_bytes()),
        );
        assert!(output.status.success());
        assert_eq!(text(&output.stderr), "", "a browser may keep it in a log");
        let (length, message) = output.stdout.split_at(4);
        assert_eq!(
            u32::from_ne_bytes(length.try_into().unwrap()) as usize,
            message.len()
        );
        serde_json::from_slice(message).unwrap()
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = Command::new("gpgconf")
            .arg("--homedir")
            .arg(self.path("gnupg"))
            .args(["--kill", "all"])
            .stderr(Stdio::null())
            .status();
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn framed(message: &[u8]) -> Vec<u8> {
    let mut bytes = (message.len() as u32).to_ne_bytes().to_vec();
    bytes.extend(message);
    bytes
}

fn run(command: &mut Command, input: &[u8]) -> Output {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // A program that refuses to read closes its side: not our concern.
    let _ = child.stdin.take().unwrap().write_all(input);
    child.wait_with_output().unwrap()
}

fn fill(origin: &str, path: &str, fields: &[&str]) -> Value {
    json!({ "v": 1, "do": "fill", "origin": origin, "path": path, "fields": fields })
}

fn no(error: &str) -> Value {
    json!({ "v": 1, "ok": false, "error": error })
}

#[test]
fn a_page_gets_its_own_entry_and_no_other() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    sandbox.add(
        "perso/github.com",
        &format!(
            "{PASSWORD}\nusername: ada\nrecovery: in the safe\n\
             otpauth://totp/GitHub:ada?secret={OTP_SECRET}\n"
        ),
    );
    sandbox.add(
        "indigo/forge",
        "forge-pw\nlogin: camille\nurl: https://gitlab.com/x?t=1\n",
    );
    sandbox.add("vela/forum", "forum-pw\nusername: nour\n");

    // Names only, and GnuPG is not even called: there is none here.
    let mut without_gpg = sandbox.isolated(env!("CARGO_BIN_EXE_chjave"));
    without_gpg.env("CHJAVE_GPG", "/nonexistent/gpg");
    let github = "https://github.com";
    assert_eq!(
        sandbox.ask_with(
            &mut without_gpg,
            json!({ "v": 1, "do": "match", "origin": "https://gist.github.com" })
        ),
        json!({ "v": 1, "ok": true, "host": "gist.github.com", "entries": [
            { "path": "perso/github.com", "fit": "here", "address": "github.com" }
        ] })
    );

    // Only what was asked for.
    assert_eq!(
        sandbox.ask(fill(github, "perso/github.com", &["username"])),
        json!({ "v": 1, "ok": true, "username": "ada" })
    );
    assert_eq!(
        sandbox.ask(fill(github, "perso/github.com", &["username", "password"])),
        json!({ "v": 1, "ok": true, "username": "ada", "password": PASSWORD })
    );
    let code = sandbox.ask(fill(github, "perso/github.com", &["otp"]));
    let digits = code["otp"].as_str().unwrap();
    assert!(digits.len() == 6 && digits.bytes().all(|byte| byte.is_ascii_digit()));
    assert_eq!(code.as_object().unwrap().len(), 3, "{code}");

    // Another site, even when the person insists.
    let mut insisting = fill(github, "indigo/forge", &["password"]);
    insisting["without_address"] = json!(true);
    let refused = json!({ "v": 1, "ok": false, "error": "other_site", "address": "gitlab.com" });
    assert_eq!(
        sandbox.ask(fill(github, "indigo/forge", &["password"])),
        refused
    );
    assert_eq!(sandbox.ask(insisting), refused);
    assert_eq!(
        sandbox.ask(fill(
            "https://github.com.evil.example",
            "perso/github.com",
            &["password"]
        ))["error"],
        "other_site"
    );
    // That refusal taught where it belongs: gitlab.com now finds it.
    let found = sandbox.ask(json!({ "v": 1, "do": "match", "origin": "https://gitlab.com" }));
    assert_eq!(found["entries"][0]["path"], "indigo/forge");

    // No address: refused until the person says they know.
    let mut forum = fill(github, "vela/forum", &["password"]);
    assert_eq!(sandbox.ask(forum.clone()), no("no_address"));
    forum["without_address"] = json!(true);
    assert_eq!(sandbox.ask(forum)["password"], "forum-pw");
    // It is not remembered: the next time asks again.
    assert_eq!(
        sandbox.ask(fill(github, "vela/forum", &["password"])),
        no("no_address")
    );

    assert_eq!(
        sandbox.ask(fill("https://gitlab.com", "indigo/forge", &["otp"])),
        no("no_otp")
    );
    for path in [
        "perso/nothing",
        "../store/perso/github.com",
        "/etc/passwd",
        "",
    ] {
        assert_eq!(
            sandbox.ask(fill(github, path, &["password"])),
            no("no_entry"),
            "{path}"
        );
    }

    // What Chjave keeps of all this: names, counts and hosts.
    let kept = fs::read_to_string(sandbox.path("data/usage.json")).unwrap();
    for secret in [
        PASSWORD, "forge-pw", "forum-pw", OTP_SECRET, "camille", "?t=1",
    ] {
        assert!(!kept.contains(secret), "{kept}");
    }
}

#[test]
fn a_search_finds_names_of_any_site_without_decrypting() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    sandbox.add("perso/github.com", "pw\n");
    sandbox.add("vela/github", "pw\n");
    let mut without_gpg = sandbox.isolated(env!("CARGO_BIN_EXE_chjave"));
    without_gpg.env("CHJAVE_GPG", "/nonexistent/gpg");
    let found = sandbox.ask_with(
        &mut without_gpg,
        json!({ "v": 1, "do": "search", "origin": "https://gitlab.com", "query": "gthb" }),
    );
    let entries = found["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 2, "{found}");
    let fit =
        |path: &str| entries.iter().find(|entry| entry["path"] == path).unwrap()["fit"].clone();
    assert_eq!(fit("perso/github.com"), "elsewhere");
    assert_eq!(fit("vela/github"), "unknown");
}

/// No key and no store are needed here: the message is refused before.
fn alone(caller: &str, input: &[u8]) -> Output {
    let home = tempfile::tempdir().unwrap();
    run(
        Command::new(env!("CARGO_BIN_EXE_chjave"))
            .env_clear()
            .env("HOME", home.path())
            .env("PASSWORD_STORE_DIR", home.path().join("none"))
            .env("CHJAVE_DATA_DIR", home.path().join("data"))
            .arg(caller),
        input,
    )
}

#[test]
fn another_extension_gets_no_word() {
    let question = framed(br#"{"v":1,"do":"match","origin":"https://github.com"}"#);
    for caller in [
        "chrome-extension://aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/",
        "chrome-extension://",
    ] {
        let output = alone(caller, &question);
        assert!(!output.status.success());
        assert!(output.stdout.is_empty() && output.stderr.is_empty());
    }
}

#[test]
fn a_broken_message_gets_a_short_no() {
    for (input, error) in [
        (framed(b"not json"), "bad_question"),
        (u32::MAX.to_ne_bytes().to_vec(), "bad_question"),
        (framed(&vec![b'x'; 100_000]), "bad_question"),
        (b"\x02".to_vec(), "bad_question"),
        (
            framed(br#"{"v":1,"do":"match","origin":"https://github.com"}"#),
            "no_store",
        ),
    ] {
        let output = alone(CALLER, &input);
        assert!(output.status.success());
        assert!(output.stderr.is_empty());
        let said: Value = serde_json::from_slice(&output.stdout[4..]).unwrap();
        assert_eq!(said, no(error));
    }
    // Closed without a question: no answer.
    let output = alone(CALLER, b"");
    assert!(output.status.success() && output.stdout.is_empty());
}

/// `chjave browser …` in a home that only holds what the test put there.
#[cfg(target_os = "macos")]
fn browser(home: &Path, arguments: &[&str]) -> (i32, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_chjave"))
        .env_clear()
        .env("HOME", home)
        .env("LC_ALL", "en_US.UTF-8")
        .arg("browser")
        .args(arguments)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    (output.status.code().unwrap(), text(&output.stdout))
}

#[cfg(target_os = "macos")]
fn files_under(folder: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for item in fs::read_dir(folder).unwrap() {
        let path = item.unwrap().path();
        if path.is_dir() {
            files.extend(files_under(&path));
        } else {
            files.push(path);
        }
    }
    files
}

#[cfg(target_os = "macos")]
#[test]
fn installs_for_the_browsers_of_this_mac_and_leaves_no_trace_after() {
    let home = tempfile::tempdir().unwrap();
    let (code, _) = browser(home.path(), &["install"]);
    assert_eq!(code, 3, "there is no browser yet");

    let support = home.path().join("Library/Application Support");
    for folder in ["Google/Chrome", "Arc/User Data"] {
        fs::create_dir_all(support.join(folder)).unwrap();
    }
    let (code, said) = browser(home.path(), &[]);
    assert_eq!(code, 0);
    assert!(said.contains("Google Chrome · not set up"), "{said}");
    assert!(said.contains("chjave browser install"), "{said}");
    assert!(files_under(home.path()).is_empty(), "status only looks");

    let (code, said) = browser(home.path(), &["install"]);
    assert_eq!(code, 0, "{said}");
    assert!(said.contains("Arc · can ask Chjave"), "{said}");
    assert!(said.contains("chrome://extensions"), "{said}");
    let mut written = files_under(home.path());
    written.sort();
    let file = "NativeMessagingHosts/app.mindlet.chjave.json";
    assert_eq!(
        written,
        [
            support.join("Arc/User Data").join(file),
            support.join("Google/Chrome").join(file)
        ]
    );
    let manifest: Value = serde_json::from_slice(&fs::read(&written[1]).unwrap()).unwrap();
    assert_eq!(manifest["allowed_origins"], json!([CALLER]));
    assert_eq!(manifest["path"], env!("CARGO_BIN_EXE_chjave"));

    let (code, said) = browser(home.path(), &["status", "--json"]);
    let states: Value = serde_json::from_str(&said).unwrap();
    assert_eq!((code, &states[0]["state"]), (0, &json!("on")));

    // Asked for by name, and not here: said, never created.
    let (code, said) = browser(home.path(), &["install", "brave"]);
    assert_eq!(code, 1);
    assert!(said.contains("Brave · not on this Mac"), "{said}");
    assert!(!support.join("BraveSoftware").exists());

    let (code, _) = browser(home.path(), &["uninstall", "arc"]);
    assert_eq!(code, 0);
    assert_eq!(files_under(home.path()).len(), 1);
    let (code, _) = browser(home.path(), &["uninstall"]);
    assert_eq!(code, 0);
    assert!(files_under(home.path()).is_empty());
}
