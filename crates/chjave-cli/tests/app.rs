//! What Chjave.app asks of the program it carries, in a home, a Homebrew and
//! an `Applications` that only hold what the test put there.
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::Value;

struct Mac {
    folder: tempfile::TempDir,
}

impl Mac {
    fn new() -> Self {
        let mac = Self {
            folder: tempfile::tempdir().unwrap(),
        };
        for folder in ["home", "homebrew/bin"] {
            fs::create_dir_all(mac.at(folder)).unwrap();
        }
        // The terminal of this person looks in Homebrew.
        let profile = format!(
            "echo Good morning\nPATH={}:/usr/bin:/bin\nexport PATH\n",
            mac.at("homebrew/bin").display()
        );
        fs::write(mac.at("home/.profile"), profile).unwrap();
        mac
    }

    fn at(&self, path: &str) -> PathBuf {
        // Links followed, as the program sees itself.
        self.folder.path().canonicalize().unwrap().join(path)
    }

    /// Chjave.app in `folder`, as the build makes it.
    fn app(&self, folder: &str) -> PathBuf {
        let contents = self.at(folder).join("Chjave.app/Contents");
        let program = contents.join("Helpers/chjave");
        fs::create_dir_all(contents.join("Helpers")).unwrap();
        fs::copy(env!("CARGO_BIN_EXE_chjave"), &program).unwrap();
        let extension = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../browser/extension");
        copy_folder(&extension, &contents.join("Resources/browser-extension"));
        program
    }

    fn run(&self, program: &Path, words: &[&str]) -> (i32, String) {
        let output = Command::new(program)
            .env_clear()
            .env("HOME", self.at("home"))
            .env("HOMEBREW_PREFIX", self.at("homebrew"))
            .env("CHJAVE_DATA_DIR", self.at("data"))
            .env("SHELL", "/bin/sh")
            .env("PATH", "/usr/bin:/bin")
            .env("LC_ALL", "en_US.UTF-8")
            .args(words)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        let said = String::from_utf8(output.stdout).unwrap();
        (output.status.code().unwrap(), said)
    }

    fn ask(&self, program: &Path, words: &[&str]) -> Value {
        let (code, said) = self.run(program, &[&["__app"], words].concat());
        assert_eq!(code, 0);
        serde_json::from_str(&said).unwrap()
    }

    /// Every file and link, but those of the apps.
    fn files(&self) -> Vec<String> {
        fn walk(folder: &Path, root: &Path, found: &mut Vec<String>) {
            for item in fs::read_dir(folder).unwrap() {
                let path = item.unwrap().path();
                if path.extension().is_some_and(|extension| extension == "app") {
                    continue;
                }
                if path.is_dir() && !path.is_symlink() {
                    walk(&path, root, found);
                } else {
                    let name = path.strip_prefix(root).unwrap();
                    found.push(name.display().to_string());
                }
            }
        }
        let mut found = Vec::new();
        walk(&self.at(""), &self.at(""), &mut found);
        found.sort();
        found
    }
}

fn copy_folder(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for item in fs::read_dir(from).unwrap() {
        let item = item.unwrap();
        let target = to.join(item.file_name());
        if item.path().is_dir() {
            copy_folder(&item.path(), &target);
        } else {
            fs::copy(item.path(), target).unwrap();
        }
    }
}

const CHROME: &str = "home/Library/Application Support/Google/Chrome";
const CHROME_FILE: &str =
    "home/Library/Application Support/Google/Chrome/NativeMessagingHosts/app.mindlet.chjave.json";

#[test]
fn nothing_is_written_until_asked_and_nothing_stays_after() {
    let mac = Mac::new();
    let app = mac.app("Applications");
    fs::create_dir_all(mac.at(CHROME)).unwrap();
    let before = mac.files();

    let state = mac.ask(&app, &["status"]);
    assert_eq!(state["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(state["program"], app.to_str().unwrap());
    assert_eq!(state["command"]["link"], Value::Null);
    assert_eq!(state["command"]["in_path"], true, "{state}");
    assert_eq!(state["browsers"].as_array().unwrap().len(), 1);
    assert_eq!(state["browsers"][0]["state"], "off");
    assert_eq!(state["extension"]["is_copied"], false);
    assert_eq!(mac.run(&app, &["__app", "repair"]).0, 0);
    assert_eq!(mac.files(), before);

    // The command.
    let state = mac.ask(&app, &["link"]);
    assert_eq!(state["problem"], Value::Null);
    let link = mac.at("homebrew/bin/chjave");
    assert_eq!(state["command"]["link"], link.to_str().unwrap());
    let (_, version) = mac.run(&link, &["--version"]);
    assert_eq!(
        version.trim(),
        concat!("chjave ", env!("CARGO_PKG_VERSION"))
    );

    // A browser, and the extension with it.
    let state = mac.ask(&app, &["install", "chrome"]);
    assert_eq!(state["browsers"][0]["state"], "on", "{state}");
    assert_eq!(state["browsers"][0]["other"], Value::Null);
    assert_eq!(state["extension"]["is_copied"], true);
    let copied = PathBuf::from(state["extension"]["folder"].as_str().unwrap());
    assert!(copied.join("_locales/fr/messages.json").is_file());
    let file: Value = serde_json::from_slice(&fs::read(mac.at(CHROME_FILE)).unwrap()).unwrap();
    assert_eq!(file["path"], app.to_str().unwrap());

    // All of it goes.
    let state = mac.ask(&app, &["uninstall", "chrome"]);
    assert_eq!(state["browsers"][0]["state"], "off");
    assert_eq!(state["extension"]["is_copied"], false);
    let state = mac.ask(&app, &["unlink"]);
    assert_eq!(state["command"]["link"], Value::Null);
    assert_eq!(mac.files(), before);
}

// `chjave browser` knows the browsers of a Mac only.
#[cfg(target_os = "macos")]
#[test]
fn the_terminal_sets_a_browser_up_the_same_way() {
    let mac = Mac::new();
    let app = mac.app("Applications");
    fs::create_dir_all(mac.at(CHROME)).unwrap();
    let before = mac.files();
    // By the link, as the person types it: the file names the app.
    mac.ask(&app, &["link"]);
    let link = mac.at("homebrew/bin/chjave");
    let (code, said) = mac.run(&link, &["browser", "install"]);
    assert_eq!(code, 0);
    let folder = mac.at("data/browser-extension");
    assert!(said.contains(folder.to_str().unwrap()), "{said}");
    assert!(folder.join("manifest.json").is_file());
    let state = mac.ask(&app, &["status"]);
    assert_eq!(state["browsers"][0]["state"], "on");
    assert_eq!(state["browsers"][0]["other"], Value::Null);

    assert_eq!(mac.run(&link, &["browser", "uninstall"]).0, 0);
    mac.ask(&app, &["unlink"]);
    assert_eq!(mac.files(), before);
}

#[test]
fn an_app_that_moved_puts_its_things_right() {
    let mac = Mac::new();
    let app = mac.app("Downloads");
    fs::create_dir_all(mac.at(CHROME)).unwrap();
    mac.ask(&app, &["link"]);
    mac.ask(&app, &["install", "chrome"]);

    fs::create_dir_all(mac.at("Applications")).unwrap();
    fs::rename(
        mac.at("Downloads/Chjave.app"),
        mac.at("Applications/Chjave.app"),
    )
    .unwrap();
    let app = mac.at("Applications/Chjave.app/Contents/Helpers/chjave");
    // A newer extension came with it.
    let shipped = mac.at("Applications/Chjave.app/Contents/Resources/browser-extension");
    fs::write(shipped.join("popup.css"), "/* newer */").unwrap();
    assert_eq!(mac.ask(&app, &["status"])["browsers"][0]["state"], "broken");

    let (code, said) = mac.run(&app, &["__app", "repair"]);
    assert_eq!((code, said.as_str()), (0, ""));
    let state = mac.ask(&app, &["status"]);
    assert_eq!(state["browsers"][0]["state"], "on");
    assert_eq!(state["browsers"][0]["other"], Value::Null);
    assert_eq!(fs::read_link(mac.at("homebrew/bin/chjave")).unwrap(), app);
    assert_eq!(
        fs::read_to_string(mac.at("data/browser-extension/popup.css")).unwrap(),
        "/* newer */"
    );
}

#[test]
fn the_command_of_the_person_stays_theirs() {
    let mac = Mac::new();
    let app = mac.app("Applications");
    let theirs = mac.at("home/.cargo/bin/chjave");
    fs::create_dir_all(theirs.parent().unwrap()).unwrap();
    fs::write(&theirs, "#!/bin/sh\necho chjave 0.3.0\n").unwrap();
    fs::set_permissions(&theirs, fs::Permissions::from_mode(0o755)).unwrap();

    let state = mac.ask(&app, &["status"]);
    assert_eq!(state["command"]["other"]["path"], theirs.to_str().unwrap());
    assert_eq!(state["command"]["other"]["version"], "0.3.0");
    let state = mac.ask(&app, &["link"]);
    assert_eq!(state["problem"]["kind"], "occupied");
    assert_eq!(state["command"]["link"], Value::Null);
    mac.ask(&app, &["unlink"]);
    assert!(theirs.exists());

    // Nor is a browser taken from it, when the app starts.
    fs::create_dir_all(mac.at(CHROME)).unwrap();
    let file = mac.at(CHROME_FILE);
    mac.ask(&app, &["install", "chrome"]);
    let written = fs::read_to_string(&file)
        .unwrap()
        .replace(app.to_str().unwrap(), theirs.to_str().unwrap());
    fs::write(&file, &written).unwrap();
    mac.run(&app, &["__app", "repair"]);
    assert_eq!(fs::read_to_string(&file).unwrap(), written);
    let state = mac.ask(&app, &["status"]);
    assert_eq!(state["browsers"][0]["state"], "on");
    assert_eq!(state["browsers"][0]["other"], theirs.to_str().unwrap());
}

#[test]
fn words_it_does_not_know_do_nothing() {
    let mac = Mac::new();
    let app = mac.app("Applications");
    for words in [
        &["__app"][..],
        &["__app", "install", "netscape"],
        &["__app", "x"],
    ] {
        assert_eq!(mac.run(&app, words), (2, String::new()));
    }
}
