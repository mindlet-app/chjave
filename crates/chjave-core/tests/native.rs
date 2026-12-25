//! The engines of the iPhone (OpenPGP and Git in this process) against the
//! programs of the Mac (`gpg` and `git`), on one store and one remote made
//! for the occasion: what one side writes, the other reads, both ways.
//! Nothing here touches the keys or the store of the person running the
//! tests.
//!
//! One test on purpose: it sets environment variables, shared by the whole
//! process.

#![cfg(feature = "native")]

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;

use chjave_core::Error;
use chjave_core::attachment::NewFile;
use chjave_core::backend::Backend;
use chjave_core::crypto::Crypto;
use chjave_core::git::{Access, Repository};
use chjave_core::openpgp::{self, Keyring};
use chjave_core::secret::Secret;
use chjave_core::store::Store;

const PASSPHRASE: &str = "correct horse battery staple";

/// A throwaway GnuPG home. Stops its agent when dropped.
struct GpgHome(PathBuf);

impl GpgHome {
    fn new(folder: &Path) -> Self {
        fs::create_dir_all(folder).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(folder, fs::Permissions::from_mode(0o700)).unwrap();
        }
        // Never a window asking for a passphrase: a test that needs one
        // fails instead of waiting.
        fs::write(
            folder.join("gpg-agent.conf"),
            "pinentry-program /usr/bin/false\n",
        )
        .unwrap();
        // Some Linux builds of GnuPG leave OCB packets off for new keys. They
        // are the hard case for the iPhone: always tested.
        fs::write(folder.join("gpg.conf"), "force-ocb\n").unwrap();
        Self(folder.to_path_buf())
    }

    /// Makes a key pair protected by `passphrase` and returns its
    /// fingerprint.
    fn make_key(&self, user_id: &str, passphrase: &str) -> String {
        gpg(&[
            "--passphrase",
            passphrase,
            "--quick-generate-key",
            user_id,
            "default",
            "default",
            "never",
        ]);
        let listing = gpg(&["--with-colons", "--list-secret-keys", user_id]);
        listing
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

fn run(command: &mut Command) -> String {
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

fn gpg(arguments: &[&str]) -> String {
    run(Command::new("gpg")
        .args(["--batch", "--pinentry-mode", "loopback"])
        .args(arguments))
}

/// What GnuPG reads in `file`, with `passphrase`.
fn gpg_decrypt(file: &Path, passphrase: &str) -> String {
    run(Command::new("gpg")
        .args([
            "--batch",
            "--quiet",
            "--pinentry-mode",
            "loopback",
            "--passphrase",
            passphrase,
        ])
        .arg("--decrypt")
        .arg(file))
}

/// The packets of an encrypted file, as GnuPG lists them without
/// decrypting it (it says it could not, and lists them all the same).
fn list_packets(file: &Path) -> String {
    let output = Command::new("gpg")
        .args(["--batch", "--list-packets", "--pinentry-mode", "cancel"])
        .arg(file)
        .stdin(Stdio::null())
        .output()
        .expect("gpg runs");
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn git(folder: &Path, arguments: &[&str]) -> String {
    run(Command::new("git").arg("-C").arg(folder).args(arguments))
}

fn installed(program: &str) -> bool {
    Command::new(program)
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok()
}

#[test]
fn a_mac_and_an_iphone_share_a_store() {
    if !installed("gpg") || !installed("git") {
        eprintln!("skipped: gpg and git are needed");
        return;
    }
    let sandbox = tempfile::tempdir().unwrap();
    let here = sandbox.path();

    // SAFETY: this is the only test of this binary, so no other thread
    // reads the environment while it changes. HOME too: libgit2 reads the
    // Git settings of the person there.
    unsafe {
        env::set_var("HOME", here);
        env::set_var("GNUPGHOME", here.join("gnupg"));
        env::set_var("GIT_CONFIG_GLOBAL", "/dev/null");
        env::set_var("GIT_CONFIG_NOSYSTEM", "1");
        env::set_var("GIT_AUTHOR_NAME", "Ada on the Mac");
        env::set_var("GIT_AUTHOR_EMAIL", "ada@example.com");
        env::set_var("GIT_COMMITTER_NAME", "Ada on the Mac");
        env::set_var("GIT_COMMITTER_EMAIL", "ada@example.com");
        env::remove_var("PASSWORD_STORE_DIR");
    }
    let gpg_home = GpgHome::new(&here.join("gnupg"));
    let ada = gpg_home.make_key("Ada Example <ada@example.com>", PASSPHRASE);
    let bob = gpg_home.make_key("Bob Example <bob@example.com>", "");

    // --- the Mac: a store, with the programs, pushed to a remote
    let mac_root = here.join("mac");
    let mac = Store::create(&mac_root, std::slice::from_ref(&ada), true).unwrap();
    let mut github = Secret::parse("from the Mac");
    github.username = Some("ada@example.com".to_string());
    github.url = Some("github.com".to_string());
    mac.add("mindlet/github", &github).unwrap();
    let written_by_gpg = mac_root.join("mindlet/github.gpg");
    let packets = list_packets(&written_by_gpg);
    assert!(
        packets.contains("aead"),
        "GnuPG writes OCB (AEAD) packets for its own keys: the hard case\n{packets}"
    );

    let remote = here.join("remote.git");
    run(Command::new("git")
        .args(["init", "--quiet", "--bare", "--initial-branch=main"])
        .arg(&remote));
    git(
        &mac_root,
        &["remote", "add", "origin", remote.to_str().unwrap()],
    );
    git(
        &mac_root,
        &["push", "--quiet", "--set-upstream", "origin", "main"],
    );

    // --- the iPhone: the key, exported from the Mac, still protected
    let export = gpg(&[
        "--passphrase",
        PASSPHRASE,
        "--armor",
        "--export-secret-keys",
        &ada,
    ]);
    let listed = openpgp::read_keys(export.as_bytes()).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].fingerprint, ada);

    let keyring = Arc::new(Keyring::new());
    let imported = keyring.import_secret_keys(export.as_bytes()).unwrap();
    assert_eq!(imported[0].fingerprint, ada);
    assert_eq!(keyring.secret_keys().len(), 1);
    assert!(keyring.is_locked());
    assert!(matches!(
        keyring.unlock("not the passphrase"),
        Err(Error::KeyLocked { .. })
    ));
    assert!(keyring.is_locked());

    // --- the iPhone clones the store, with libgit2
    let access = Arc::new(Access {
        author: Some((
            "Ada on the iPhone".to_string(),
            "ada@example.com".to_string(),
        )),
        known_hosts: Some(here.join("known_hosts")),
        ..Access::default()
    });
    let phone_root = here.join("phone");
    Repository::clone_with(remote.to_str().unwrap(), &phone_root, Arc::clone(&access)).unwrap();
    let crypto: Arc<dyn Crypto> = keyring.clone();
    let phone =
        Store::open_with(&phone_root, Backend::native(crypto, Arc::clone(&access))).unwrap();
    let phone_git = phone.repository().unwrap();
    let status = phone_git.status().unwrap();
    assert_eq!(status.branch.as_deref(), Some("main"));
    assert_eq!(status.upstream.as_deref(), Some("origin/main"));
    assert_eq!((status.ahead, status.behind, status.uncommitted), (0, 0, 0));
    assert_eq!(
        phone
            .entries()
            .unwrap()
            .iter()
            .map(|entry| entry.path.as_str())
            .collect::<Vec<_>>(),
        ["mindlet/github"]
    );

    // Locked, it cannot read; unlocked, it reads what GnuPG wrote.
    assert!(matches!(
        phone.read("mindlet/github"),
        Err(Error::KeyLocked { .. })
    ));
    keyring.unlock(PASSPHRASE).unwrap();
    assert!(!keyring.is_locked());
    assert_eq!(phone.read("mindlet/github").unwrap(), github);

    // --- the iPhone writes; GnuPG on the Mac reads it
    let qonto = Secret::parse("from the iPhone\nlogin: ada");
    phone.add("banque/qonto", &qonto).unwrap();
    let last = &phone_git.log(1, None).unwrap()[0];
    assert_eq!(last.message, "Add banque/qonto");
    assert_eq!(last.author, "Ada on the iPhone");
    assert_eq!(phone_git.status().unwrap().ahead, 1);
    assert_eq!(phone_git.unsent().unwrap().len(), 1);

    let report = phone_git.sync().unwrap();
    assert_eq!(report.sent.len(), 1);
    assert!(report.received.is_empty());
    assert_eq!(phone_git.status().unwrap().ahead, 0);
    assert!(phone_git.status().unwrap().last_sync.is_some());

    git(&mac_root, &["pull", "--quiet"]);
    assert_eq!(
        gpg_decrypt(&mac_root.join("banque/qonto.gpg"), PASSPHRASE),
        qonto.to_text().as_str()
    );
    assert_eq!(
        git(&mac_root, &["log", "-1", "--format=%an|%s"]).trim(),
        "Ada on the iPhone|Add banque/qonto"
    );

    // --- the Mac changes something; the iPhone receives it
    mac.add("perso/mail", &Secret::parse("mac mail")).unwrap();
    let mac_git = mac.repository().unwrap();
    assert_eq!(mac_git.sync().unwrap().sent.len(), 1);
    let report = phone_git.sync().unwrap();
    assert_eq!(report.received.len(), 1);
    assert_eq!(report.received[0].message, "Add perso/mail");
    assert_eq!(phone.read("perso/mail").unwrap().password, "mac mail");

    // --- both change the iPhone side and the Mac side: a fast-forward is
    // impossible, the iPhone's change goes on top of the Mac's.
    mac.add("perso/bank", &Secret::parse("mac bank")).unwrap();
    mac_git.sync().unwrap();
    phone
        .add("perso/shop", &Secret::parse("phone shop"))
        .unwrap();
    let report = phone_git.sync().unwrap();
    assert_eq!(report.received.len(), 1);
    assert_eq!(report.sent.len(), 1);
    let history: Vec<String> = phone_git
        .log(3, None)
        .unwrap()
        .into_iter()
        .map(|commit| commit.message)
        .collect();
    assert_eq!(
        history,
        ["Add perso/shop", "Add perso/bank", "Add perso/mail"]
    );
    mac_git.sync().unwrap();
    assert!(mac_root.join("perso/shop.gpg").exists());

    // --- a conflict: both change the same entry
    let mut theirs = github.clone();
    theirs.username = Some("ada@mac.example".to_string());
    mac.update("mindlet/github", &theirs, &["username"])
        .unwrap();
    mac_git.sync().unwrap();
    let mut mine = phone.read("mindlet/github").unwrap();
    mine.password = "from the iPhone".to_string();
    phone
        .update("mindlet/github", &mine, &["password"])
        .unwrap();
    assert!(matches!(phone_git.sync(), Err(Error::Conflict)));

    let conflicts = phone.conflicts().unwrap();
    assert_eq!(conflicts.len(), 1);
    assert_eq!(conflicts[0].path, "mindlet/github");
    let mine_side = conflicts[0].mine.clone().unwrap();
    let theirs_side = conflicts[0].theirs.clone().unwrap();
    let base_side = conflicts[0].base.clone().unwrap();
    assert_eq!(theirs_side.last.message, "Edit mindlet/github: username");
    assert_eq!(theirs_side.last.author, "Ada on the Mac");
    assert_eq!(mine_side.last.message, "Edit mindlet/github: password");
    assert_eq!(
        phone
            .read_version("mindlet/github", &base_side.tip)
            .unwrap(),
        github
    );
    let read_theirs = phone
        .read_version("mindlet/github", &theirs_side.tip)
        .unwrap();
    let read_mine = phone
        .read_version("mindlet/github", &mine_side.tip)
        .unwrap();
    assert_eq!(read_theirs.username.as_deref(), Some("ada@mac.example"));
    assert_eq!(read_mine.password, "from the iPhone");

    let mut merged = read_mine.clone();
    merged.username = read_theirs.username.clone();
    phone
        .settle(&[("mindlet/github".to_string(), Some(merged.clone()))])
        .unwrap();
    assert_eq!(phone.read("mindlet/github").unwrap(), merged);
    assert!(phone.conflicts().unwrap().is_empty());
    assert_eq!(
        phone_git.log(1, None).unwrap()[0].message,
        "Settle mindlet/github"
    );
    let report = phone_git.sync().unwrap();
    assert!(!report.sent.is_empty());
    mac_git.sync().unwrap();
    assert_eq!(
        gpg_decrypt(&written_by_gpg, PASSPHRASE),
        merged.to_text().as_str()
    );

    // --- the history of an entry, the same on both sides
    let on_phone: Vec<String> = phone
        .versions("mindlet/github")
        .unwrap()
        .into_iter()
        .map(|version| version.commit.message)
        .collect();
    let on_mac: Vec<String> = mac
        .versions("mindlet/github")
        .unwrap()
        .into_iter()
        .map(|version| version.commit.message)
        .collect();
    assert_eq!(on_phone, on_mac);
    assert_eq!(
        on_phone.first().map(String::as_str),
        Some("Settle mindlet/github")
    );

    // --- a rename, followed through the history on the iPhone
    phone.rename("perso/shop", "perso/boutique").unwrap();
    let versions = phone.versions("perso/boutique").unwrap();
    assert_eq!(versions.len(), 2);
    assert_eq!(versions[1].path, "perso/shop");

    // --- a folder shared with someone the iPhone does not know yet
    fs::create_dir_all(phone_root.join("shared")).unwrap();
    fs::write(phone_root.join("shared/.gpg-id"), format!("{ada}\n{bob}\n")).unwrap();
    assert!(matches!(
        phone.add("shared/wifi", &Secret::parse("hunter2")),
        Err(Error::PublicKeyMissing { key }) if key == bob
    ));
    let bob_key = gpg(&["--armor", "--export", &bob]);
    keyring.import_public_keys(bob_key.as_bytes()).unwrap();
    assert_eq!(keyring.public_keys().len(), 1);
    phone.add("shared/wifi", &Secret::parse("hunter2")).unwrap();
    // For both of them, and GnuPG reads it.
    let wifi = phone_root.join("shared/wifi.gpg");
    let packets = list_packets(&wifi);
    assert_eq!(
        packets.matches(":pubkey enc packet:").count(),
        2,
        "{packets}"
    );
    assert_eq!(gpg_decrypt(&wifi, PASSPHRASE), "hunter2\n");

    // --- a whole folder renamed on the iPhone: its files only move, in one
    // commit, and the Mac follows their history
    let moved = phone.rename_folder("banque", "archives/banque").unwrap();
    assert_eq!(
        moved,
        [(
            "banque/qonto".to_string(),
            "archives/banque/qonto".to_string()
        )]
    );
    assert_eq!(phone.read("archives/banque/qonto").unwrap(), qonto);
    assert!(!phone_root.join("banque").exists());

    // --- a name that reads as a pattern takes nothing else with it
    for name in ["wifi?", "wifi1", "wifi2"] {
        let path = format!("archives/{name}");
        phone.add(&path, &Secret::parse(name)).unwrap();
    }
    phone.remove("archives/wifi?").unwrap();
    let tracked = git(&phone_root, &["ls-files", "archives"]);
    assert_eq!(
        tracked.lines().collect::<Vec<_>>(),
        [
            "archives/banque/qonto.gpg",
            "archives/wifi1.gpg",
            "archives/wifi2.gpg"
        ]
    );

    // --- moved into the shared folder: encrypted again for both readers.
    // Locked, it cannot be, and nothing moves.
    let everything = phone.entries().unwrap();
    keyring.lock();
    assert!(matches!(
        phone.rename_folder("perso", "shared/perso"),
        Err(Error::KeyLocked { .. })
    ));
    assert_eq!(phone.entries().unwrap(), everything);
    keyring.unlock(PASSPHRASE).unwrap();
    let moved = phone.rename_folder("perso", "shared/perso").unwrap();
    assert_eq!(moved.len(), 3);
    let packets = list_packets(&phone_root.join("shared/perso/mail.gpg"));
    assert_eq!(
        packets.matches(":pubkey enc packet:").count(),
        2,
        "{packets}"
    );
    let last = &phone_git.log(1, None).unwrap()[0];
    assert_eq!(last.message, "Rename perso to shared/perso");
    phone_git.sync().unwrap();
    mac_git.sync().unwrap();
    assert!(!mac_root.join("perso").exists());
    assert_eq!(
        gpg_decrypt(&mac_root.join("shared/perso/mail.gpg"), PASSPHRASE),
        "mac mail\n"
    );
    assert_eq!(
        mac.versions("archives/banque/qonto").unwrap()[1].path,
        "banque/qonto"
    );

    // --- a file kept with an entry: hidden from the lists of the iPhone,
    // it goes where the entry goes
    let key: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
    let new_file = |name: &str, content: &[u8]| NewFile {
        name: name.to_string(),
        content: content.to_vec().into(),
        quarantine: None,
        replace: true,
    };
    let bank = "archives/banque/qonto";
    mac.attach(bank, &[new_file("clé \"prod\".p8", &key)])
        .unwrap();
    mac_git.sync().unwrap();
    let everything = phone.entries().unwrap();
    phone_git.sync().unwrap();
    assert_eq!(phone.entries().unwrap(), everything);
    let name = phone.attachments(bank).unwrap().remove(0).name;
    assert_eq!(name, "clé \"prod\".p8");
    assert_eq!(*phone.read_attachment(bank, &name).unwrap(), key);
    let change = phone.attachment_change(bank, &name).unwrap().unwrap();
    assert_eq!(change.author, "Ada on the Mac");

    let before = phone_git.unsent().unwrap().len();
    phone.rename(bank, "shared/qonto").unwrap();
    assert_eq!(phone_git.unsent().unwrap().len(), before + 1);
    assert!(!phone_root.join("archives/banque").exists());
    assert_eq!(*phone.read_attachment("shared/qonto", &name).unwrap(), key);
    let encrypted = phone_root.join(format!("shared/qonto.files/{name}.gpg"));
    let packets = list_packets(&encrypted);
    assert_eq!(packets.matches(":pubkey enc packet:").count(), 2);

    // Only the list written by hand above.
    let left = git(&phone_root, &["status", "--porcelain"]);
    assert_eq!(left.trim(), "?? shared/.gpg-id");
    let version = phone.versions("shared/qonto").unwrap().remove(0);
    phone.remove("shared/qonto").unwrap();
    assert!(!phone_root.join("shared/qonto.files").exists());
    assert_eq!(git(&phone_root, &["status", "--porcelain"]), left);
    phone.bring_back("shared/qonto", &version).unwrap();
    assert_eq!(*phone.read_attachment("shared/qonto", &name).unwrap(), key);
    assert_eq!(git(&phone_root, &["status", "--porcelain"]), left);

    // Both sides replace it: both are kept, and nobody is asked.
    phone_git.sync().unwrap();
    mac_git.sync().unwrap();
    mac.attach("shared/qonto", &[new_file(&name, b"mac")])
        .unwrap();
    mac_git.sync().unwrap();
    phone
        .attach("shared/qonto", &[new_file(&name, b"phone")])
        .unwrap();
    for (_, result) in phone.sync().unwrap() {
        result.unwrap();
    }
    assert_eq!(
        **phone.read_attachment("shared/qonto", &name).unwrap(),
        *b"mac"
    );
    let second = "clé \"prod\" (2).p8";
    assert_eq!(
        **phone.read_attachment("shared/qonto", second).unwrap(),
        *b"phone"
    );
    phone.detach("shared/qonto", second).unwrap();
    assert_eq!(phone.attachments("shared/qonto").unwrap().len(), 1);
    phone_git.sync().unwrap();
    mac_git.sync().unwrap();
    assert_eq!(mac.attachments("shared/qonto").unwrap().len(), 1);

    // --- locked again: nothing reads, and the copy without passphrase is gone
    keyring.lock();
    assert!(keyring.is_locked());
    assert!(matches!(
        phone.read("shared/perso/mail"),
        Err(Error::KeyLocked { .. })
    ));
}
