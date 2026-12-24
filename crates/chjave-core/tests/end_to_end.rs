//! The whole path, with the real `gpg` and `git` programs, on a store and a
//! key made for the occasion in a temporary folder. Nothing here touches
//! the keys or the store of the person running the tests.
//!
//! There is one test on purpose: it sets environment variables, which are
//! shared by the whole process, so nothing else may run beside it.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use chjave_core::Error;
use chjave_core::audit;
use chjave_core::git::Repository;
use chjave_core::gpg::{Gpg, Protection};
use chjave_core::health;
use chjave_core::import;
use chjave_core::otp::Totp;
use chjave_core::secret::Secret;
use chjave_core::share;
use chjave_core::store::Store;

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
        Self(folder.to_path_buf())
    }

    /// Makes a key pair without a passphrase and returns its fingerprint.
    fn make_key(&self, user_id: &str) -> String {
        run(Command::new("gpg").args([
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
        ]));
        let listing =
            run(Command::new("gpg").args(["--batch", "--with-colons", "--list-secret-keys"]));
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
fn a_store_from_creation_to_sync() {
    if !installed("gpg") || !installed("git") {
        eprintln!("skipped: gpg and git are needed");
        return;
    }
    let sandbox = tempfile::tempdir().unwrap();
    let here = sandbox.path();

    // SAFETY: this is the only test of this binary, so no other thread
    // reads the environment while it changes.
    unsafe {
        env::set_var("GNUPGHOME", here.join("gnupg"));
        env::set_var("GIT_CONFIG_GLOBAL", "/dev/null");
        env::set_var("GIT_CONFIG_NOSYSTEM", "1");
        env::set_var("GIT_AUTHOR_NAME", "Ada");
        env::set_var("GIT_AUTHOR_EMAIL", "ada@example.com");
        env::set_var("GIT_COMMITTER_NAME", "Ada");
        env::set_var("GIT_COMMITTER_EMAIL", "ada@example.com");
        env::remove_var("PASSWORD_STORE_DIR");
    }
    let gpg_home = GpgHome::new(&here.join("gnupg"));
    let fingerprint = gpg_home.make_key("Ada Example <ada@example.com>");

    // --- create
    let root = here.join("store");
    let store = Store::create(&root, std::slice::from_ref(&fingerprint), true).unwrap();
    assert!(store.entries().unwrap().is_empty());
    assert_eq!(
        store.recipients("anything").unwrap(),
        std::slice::from_ref(&fingerprint)
    );

    // --- add, read
    let github = Secret {
        password: "correct horse".to_string(),
        username: Some("ada@example.com".to_string()),
        url: Some("github.com".to_string()),
        otp_uri: Some(
            "otpauth://totp/GitHub:ada?secret=JBSWY3DPEHPK3PXP&issuer=GitHub".to_string(),
        ),
        env: None,
        expires: None,
        notes: "recovery codes are in the safe".to_string(),
    };
    store.add("mindlet/github", &github).unwrap();
    assert!(store.contains("mindlet/github"));
    assert_eq!(store.read("mindlet/github").unwrap(), github);
    assert_eq!(store.folders().unwrap(), ["mindlet"]);

    // The file on disk is what `pass` and `pass-otp` expect.
    let plain = run(Command::new("gpg")
        .args(["--quiet", "--batch", "--decrypt"])
        .arg(root.join("mindlet/github.gpg")));
    assert!(plain.starts_with("correct horse\nusername: ada@example.com\n"));

    // The two-factor code can be computed from what was read back.
    let read = store.read("mindlet/github").unwrap();
    let totp = Totp::from_uri(read.otp_uri.as_deref().unwrap()).unwrap();
    assert_eq!(totp.code_at(0).code.len(), 6);

    // --- refusals
    assert!(matches!(
        store.add("mindlet/github", &github),
        Err(Error::EntryExists { .. })
    ));
    assert!(matches!(
        store.read("mindlet/missing"),
        Err(Error::EntryNotFound { .. })
    ));
    for name in [
        "../outside",
        "/absolute",
        ".hidden/x",
        "a//b",
        "trailing/",
        "",
    ] {
        assert!(
            matches!(store.read(name), Err(Error::InvalidName { .. })),
            "{name:?}"
        );
    }

    // --- update, and what the history says
    let mut changed = github.clone();
    changed.password = "battery staple".to_string();
    let fields = github.changed_fields(&changed);
    assert_eq!(fields, ["password"]);
    store.update("mindlet/github", &changed, &fields).unwrap();
    assert_eq!(
        store.read("mindlet/github").unwrap().password,
        "battery staple"
    );

    let repository = store.repository().unwrap();
    let messages: Vec<String> = repository
        .log(10, None)
        .unwrap()
        .into_iter()
        .map(|commit| commit.message)
        .collect();
    assert_eq!(
        messages,
        [
            "Edit mindlet/github: password",
            "Add mindlet/github",
            "Create the password store"
        ]
    );
    let history = repository
        .log(10, Some(Path::new("mindlet/github.gpg")))
        .unwrap();
    assert_eq!(history.len(), 2);
    assert_eq!(history[0].author, "Ada");

    // --- sync with a remote
    let status = repository.status().unwrap();
    assert!(status.is_repository && status.upstream.is_none());
    assert!(matches!(repository.sync(), Err(Error::NoRemote)));

    let remote = here.join("remote.git");
    run(Command::new("git")
        .args(["init", "--quiet", "--bare", "--initial-branch=main"])
        .arg(&remote));
    git(
        &root,
        &["remote", "add", "origin", remote.to_str().unwrap()],
    );
    git(
        &root,
        &["push", "--quiet", "--set-upstream", "origin", "main"],
    );

    store.add("banque/qonto", &Secret::parse("pw")).unwrap();
    let status = repository.status().unwrap();
    assert_eq!((status.ahead, status.behind, status.uncommitted), (1, 0, 0));
    assert_eq!(repository.unsent().unwrap().len(), 1);

    let report = repository.sync().unwrap();
    assert_eq!(report.sent.len(), 1);
    assert_eq!(report.sent[0].message, "Add banque/qonto");
    assert!(report.received.is_empty());
    assert_eq!(repository.status().unwrap().ahead, 0);

    // Someone else pushes a change: the next sync receives it.
    let other = here.join("other");
    run(Command::new("git")
        .args(["clone", "--quiet"])
        .arg(&remote)
        .arg(&other));
    fs::write(other.join("note.txt"), "hello").unwrap();
    git(&other, &["add", "note.txt"]);
    git(
        &other,
        &[
            "commit",
            "--quiet",
            "--no-gpg-sign",
            "--message",
            "A change from elsewhere",
        ],
    );
    git(&other, &["push", "--quiet"]);

    let report = repository.sync().unwrap();
    assert_eq!(report.received.len(), 1);
    assert_eq!(report.received[0].message, "A change from elsewhere");
    assert!(root.join("note.txt").exists());

    // --- a conflict: both sides change the same entry
    git(&other, &["pull", "--quiet"]);
    let theirs_store = Store::open(&other).unwrap();
    let mut theirs = theirs_store.read("mindlet/github").unwrap();
    theirs.username = Some("ada@other.example".to_string());
    theirs_store
        .update("mindlet/github", &theirs, &["username"])
        .unwrap();
    git(&other, &["push", "--quiet"]);
    let mut mine = store.read("mindlet/github").unwrap();
    mine.password = "mine only".to_string();
    store
        .update("mindlet/github", &mine, &["password"])
        .unwrap();
    assert!(matches!(repository.sync(), Err(Error::Conflict)));
    let conflicts = store.conflicts().unwrap();
    assert_eq!(conflicts.len(), 1);
    assert_eq!(conflicts[0].path, "mindlet/github");
    let mine_side = conflicts[0].mine.clone().unwrap();
    let theirs_side = conflicts[0].theirs.clone().unwrap();
    assert_eq!(theirs_side.last.message, "Edit mindlet/github: username");
    let base_side = conflicts[0].base.clone().unwrap();
    assert_eq!(
        store
            .read_version("mindlet/github", &base_side.tip)
            .unwrap(),
        changed
    );
    let read_theirs = store
        .read_version("mindlet/github", &theirs_side.tip)
        .unwrap();
    let read_mine = store
        .read_version("mindlet/github", &mine_side.tip)
        .unwrap();
    assert_eq!(read_theirs.username.as_deref(), Some("ada@other.example"));
    assert_eq!(read_mine.password, "mine only");
    // My password, their username.
    let mut merged = read_mine.clone();
    merged.username = read_theirs.username.clone();
    store
        .settle(&[("mindlet/github".to_string(), Some(merged.clone()))])
        .unwrap();
    assert_eq!(store.read("mindlet/github").unwrap(), merged);
    assert!(store.conflicts().unwrap().is_empty());
    assert_eq!(
        repository.log(1, None).unwrap()[0].message,
        "Settle mindlet/github"
    );
    let report = repository.sync().unwrap();
    assert!(report.received.is_empty());
    assert!(!report.sent.is_empty());
    assert_eq!(repository.status().unwrap().ahead, 0);
    // Back to what the rest of the test expects.
    store
        .update("mindlet/github", &changed, &["password", "username"])
        .unwrap();

    // --- remove
    store.remove("banque/qonto").unwrap();
    assert!(!store.contains("banque/qonto"));
    assert!(!root.join("banque").exists(), "the empty folder goes too");
    assert_eq!(
        repository.log(1, None).unwrap()[0].message,
        "Remove banque/qonto"
    );

    // --- health
    let report = health::inspect(&root);
    assert!(report.store_exists && report.git_found);
    assert_eq!(report.entry_count, 1);
    assert_eq!(report.usable_keys.len(), 1);
    assert_eq!(
        report.usable_keys[0].user_id,
        "Ada Example <ada@example.com>"
    );
    assert!(report.gpg_version.is_some());
    assert!(report.git_version.is_some());

    // --- rename, as `pass mv`: same keys, the file only moves
    let content = store.read("mindlet/github").unwrap();
    store.rename("mindlet/github", "perso/github").unwrap();
    assert!(!store.contains("mindlet/github") && store.contains("perso/github"));
    assert!(!root.join("mindlet").exists(), "the empty folder goes too");
    assert_eq!(store.read("perso/github").unwrap(), content);
    assert_eq!(
        repository.log(1, None).unwrap()[0].message,
        "Rename mindlet/github to perso/github"
    );
    let followed = repository
        .log(10, Some(Path::new("perso/github.gpg")))
        .unwrap();
    assert!(
        followed
            .iter()
            .any(|commit| commit.message == "Add mindlet/github"),
        "the history follows the entry"
    );
    // The same name: nothing to do, and no commit.
    let commits = repository.log(100, None).unwrap().len();
    store.rename("perso/github", "perso/github").unwrap();
    assert_eq!(repository.log(100, None).unwrap().len(), commits);
    assert!(matches!(
        store.rename("perso/nothing", "perso/else"),
        Err(Error::EntryNotFound { .. })
    ));
    assert!(matches!(
        store.rename("perso/github", "../outside"),
        Err(Error::InvalidName { .. })
    ));

    // --- versions: the old ones can be read, and brought back
    let versions = store.versions("perso/github").unwrap();
    let names: Vec<(&str, &str)> = versions
        .iter()
        .map(|version| (version.commit.message.as_str(), version.path.as_str()))
        .collect();
    assert_eq!(
        names,
        [
            ("Rename mindlet/github to perso/github", "perso/github"),
            ("Edit mindlet/github: password, username", "mindlet/github"),
            // The merge that settled the conflict is a version; the two
            // sides it joined are versions too.
            ("Settle mindlet/github", "mindlet/github"),
            ("Edit mindlet/github: password", "mindlet/github"),
            ("Edit mindlet/github: username", "mindlet/github"),
            ("Edit mindlet/github: password", "mindlet/github"),
            ("Add mindlet/github", "mindlet/github"),
        ]
    );
    let first = versions.last().unwrap();
    assert_eq!(
        store
            .read_version(&first.path, &first.commit.id)
            .unwrap()
            .password,
        "correct horse"
    );
    assert!(store.read_version("../x", &first.commit.id).is_err());
    assert!(store.read_version(&first.path, "--help").is_err());
    let restored = store
        .restore("perso/github", first, &["password", "notes"])
        .unwrap();
    // The notes were the same: only the password comes back.
    assert_eq!(restored, ["password"]);
    assert_eq!(
        store.read("perso/github").unwrap().password,
        "correct horse"
    );
    assert_eq!(
        repository.log(1, None).unwrap()[0].message,
        "Restore perso/github: password"
    );
    assert_eq!(store.versions("perso/github").unwrap().len(), 8);
    // Nothing differs any more: no new version.
    assert!(
        store
            .restore("perso/github", first, &["password"])
            .unwrap()
            .is_empty()
    );
    assert_eq!(store.versions("perso/github").unwrap().len(), 8);
    let content = store.read("perso/github").unwrap();

    // A folder encrypted for two people: the entry is encrypted again for them.
    run(Command::new("gpg").args([
        "--batch",
        "--pinentry-mode",
        "loopback",
        "--passphrase",
        "",
        "--quick-generate-key",
        "Bob <bob@example.com>",
        "default",
        "default",
        "never",
    ]));
    let bob = run(Command::new("gpg").args([
        "--batch",
        "--with-colons",
        "--list-keys",
        "bob@example.com",
    ]))
    .lines()
    .find_map(|line| line.strip_prefix("fpr:"))
    .and_then(|rest| rest.split(':').find(|field| !field.is_empty()))
    .expect("Bob's fingerprint")
    .to_string();
    fs::create_dir_all(root.join("equipe")).unwrap();
    fs::write(
        root.join("equipe/.gpg-id"),
        format!("{fingerprint}\n{bob}\n"),
    )
    .unwrap();
    store.add("perso/taken", &Secret::parse("pw")).unwrap();
    assert!(matches!(
        store.rename("perso/github", "perso/taken"),
        Err(Error::EntryExists { .. })
    ));
    store.remove("perso/taken").unwrap();

    // --- deleted by mistake: it comes back as it was, a folder too
    assert_eq!(store.undelete("perso/taken").unwrap(), ["perso/taken"]);
    assert!(store.contains("perso/taken"));
    assert!(store.undelete("perso/taken").unwrap().is_empty());
    let before = store.entries().unwrap();
    let lost: Vec<String> = before
        .iter()
        .map(|entry| entry.path.clone())
        .filter(|path| path.starts_with("perso/"))
        .collect();
    store.remove_folder("perso").unwrap();
    assert!(!store.contains("perso/taken"));
    assert_eq!(store.undelete("perso").unwrap(), lost);
    assert_eq!(store.entries().unwrap(), before);
    store.remove("perso/taken").unwrap();
    store.rename("perso/github", "equipe/github").unwrap();
    let packets = run(Command::new("gpg")
        .args(["--batch", "--list-packets"])
        .arg(root.join("equipe/github.gpg")));
    assert_eq!(
        packets.matches(":pubkey enc packet:").count(),
        2,
        "{packets}"
    );
    assert_eq!(store.read("equipe/github").unwrap(), content);
    // Back where the rest of the test expects it.
    store.rename("equipe/github", "mindlet/github").unwrap();
    assert!(
        root.join("equipe/.gpg-id").exists(),
        "a folder with its keys stays"
    );
    fs::remove_dir_all(root.join("equipe")).unwrap();

    // --- a machine without the private key says so
    let stranger = GpgHome::new(&here.join("stranger"));
    // SAFETY: as above, this test is alone in its process.
    unsafe { env::set_var("GNUPGHOME", &stranger.0) };
    assert!(matches!(
        store.read("mindlet/github"),
        Err(Error::KeyMissing { .. })
    ));
    assert!(matches!(
        store.add("mindlet/new", &Secret::parse("pw")),
        Err(Error::RecipientUnusable { .. })
    ));

    // --- a new machine: the key comes from its backup, the store from the remote
    let gpg = Gpg::find().unwrap();
    let backup = here.join("backup.asc");
    // SAFETY: as above.
    unsafe { env::set_var("GNUPGHOME", &gpg_home.0) };
    gpg.export_secret_key(&fingerprint, &backup).unwrap();
    unsafe { env::set_var("GNUPGHOME", &stranger.0) };
    let imported = gpg.import_keys(&backup).unwrap();
    assert_eq!(imported.len(), 1);
    assert_eq!(imported[0].fingerprint, fingerprint);

    Repository::clone_from(remote.to_str().unwrap(), here.join("copy")).unwrap();
    let copy = Store::open(here.join("copy")).unwrap();
    assert!(copy.read("mindlet/github").unwrap().has_otp());
    // The imported key is trusted: encrypting for it works.
    copy.add("mindlet/new", &Secret::parse("pw")).unwrap();

    // --- the health of the entries: reused, weak, old, no second factor
    let shared = "Soleil2024!\nurl: https://a.example";
    copy.add("web/a", &Secret::parse(shared)).unwrap();
    copy.add("web/b", &Secret::parse(shared)).unwrap();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let report = audit::audit(&copy, now).unwrap();
    assert!(report.unreadable.is_empty());
    assert_eq!(report.checked, copy.entries().unwrap().len());
    assert!(
        report
            .reused
            .contains(&vec!["web/a".to_string(), "web/b".to_string()])
    );
    assert!(report.weak.contains(&audit::Weak {
        path: "mindlet/new".to_string(),
        weakness: audit::Weakness::Short(2),
    }));
    assert!(
        report
            .weak
            .iter()
            .any(|weak| weak.path == "web/a" && weak.weakness == audit::Weakness::Common)
    );
    assert!(report.without_otp.contains(&"web/a".to_string()));
    assert!(report.old.is_empty());
    assert_eq!(report.keys.len(), 1);
    assert_eq!(
        report.keys[0].key.as_ref().unwrap().fingerprint,
        fingerprint
    );
    // Three years later, every password dated by the history is old.
    let later = audit::audit(&copy, now + 3 * 365 * 24 * 60 * 60).unwrap();
    assert!(later.old.iter().any(|aged| aged.path == "web/a"));

    // --- an import: many entries, one change; a taken name stops it all
    let file = import::read(
        "Title,URL,Username,Password\nOne,https://one.example,ada@one.example,p1\nTwo,,,p2\n",
    );
    let entries: Vec<(String, Secret)> = file
        .rows
        .iter()
        .map(|row| {
            (
                format!("imported/{}", import::propose_name(row)),
                row.secret.clone(),
            )
        })
        .collect();
    copy.import(&entries).unwrap();
    assert_eq!(copy.read("imported/one").unwrap().password, "p1");
    assert_eq!(copy.read("imported/two").unwrap().password, "p2");
    let copy_repository = copy.repository().unwrap();
    assert_eq!(
        copy_repository.log(1, None).unwrap()[0].message,
        "Import 2 entries"
    );
    assert!(matches!(
        copy.import(&entries),
        Err(Error::EntryExists { .. })
    ));

    // --- sharing a folder: one more key, checked; then one less
    let camille_home = GpgHome::new(&here.join("camille"));
    run(Command::new("gpg")
        .arg("--homedir")
        .arg(&camille_home.0)
        .args([
            "--batch",
            "--pinentry-mode",
            "loopback",
            "--passphrase",
            "",
            "--quick-generate-key",
            "Camille Example <camille@example.com>",
            "default",
            "default",
            "never",
        ]));
    let camille_key = run(Command::new("gpg")
        .arg("--homedir")
        .arg(&camille_home.0)
        .args(["--armor", "--export", "camille@example.com"]));
    let offered = gpg.read_keys(camille_key.as_bytes()).unwrap();
    assert_eq!(offered.len(), 1);
    assert_eq!(offered[0].name(), "Camille Example");
    // Read, not yet known.
    assert!(gpg.public_key(&offered[0].fingerprint).is_none());
    assert!(matches!(
        gpg.read_keys(b"not a key"),
        Err(Error::NoKeyFound)
    ));

    let before = share::sharing(&copy, &gpg, "imported").unwrap();
    assert_eq!(before.decided_by, "");
    assert_eq!(before.people.len(), 1);
    assert!(before.people[0].is_mine);

    let count = share::add(
        &copy,
        &gpg,
        "imported",
        camille_key.as_bytes(),
        &offered[0].fingerprint,
    )
    .unwrap();
    assert_eq!(count, 2);
    let after = share::sharing(&copy, &gpg, "imported").unwrap();
    assert_eq!(after.decided_by, "imported");
    assert_eq!(after.people.len(), 2);
    let camille = &after.people[1];
    assert!(!camille.is_mine);
    assert!(camille.certified.is_some());
    assert_eq!(camille.name(), "Camille Example");
    // Camille's key opens it now.
    let camille_reads = run(Command::new("gpg")
        .arg("--homedir")
        .arg(&camille_home.0)
        .args(["--batch", "--quiet", "--decrypt"])
        .arg(copy.root().join("imported/one.gpg")));
    assert!(camille_reads.starts_with("p1"));
    assert_eq!(
        copy_repository.log(1, None).unwrap()[0].message,
        "Share imported with Camille Example"
    );
    // Other folders did not change.
    assert_eq!(share::sharing(&copy, &gpg, "web").unwrap().people.len(), 1);

    // Taking yourself off would lock you out.
    assert!(matches!(
        share::remove(&copy, &gpg, "imported", &fingerprint, &[]),
        Err(Error::LastOwnKey)
    ));
    share::remove(
        &copy,
        &gpg,
        "imported",
        &camille.recipient,
        &["imported/one".to_string()],
    )
    .unwrap();
    assert_eq!(
        share::sharing(&copy, &gpg, "imported")
            .unwrap()
            .people
            .len(),
        1
    );
    assert_eq!(copy.read("imported/one").unwrap().password, "p1");
    let to_change = audit::audit(&copy, now).unwrap().to_change;
    assert_eq!(to_change.len(), 1);
    assert_eq!(to_change[0].path, "imported/one");
    assert_eq!(to_change[0].person, "Camille Example");
    // A new password settles it. The clock moves on first: dates are seconds.
    std::thread::sleep(std::time::Duration::from_millis(1100));
    let mut one = copy.read("imported/one").unwrap();
    one.password = "p1-new".to_string();
    copy.update("imported/one", &one, &["password"]).unwrap();
    assert!(audit::audit(&copy, now).unwrap().to_change.is_empty());

    // --- a folder moved whole: one commit, histories followed
    let one = copy.read("imported/one").unwrap();
    let inside: Vec<String> = copy
        .entries()
        .unwrap()
        .into_iter()
        .filter(|entry| entry.path.starts_with("imported/"))
        .map(|entry| entry.path)
        .collect();
    let versions = copy.versions("imported/one").unwrap().len();
    fs::write(copy.root().join("imported/.DS_Store"), "x").unwrap();
    let commits = git(copy.root(), &["rev-list", "--count", "HEAD"]);
    let moved = copy
        .rename_folder("imported", "societe/clients/imported")
        .unwrap();
    assert_eq!(moved.len(), inside.len());
    assert!(!copy.root().join("imported").exists());
    assert_eq!(copy.read("societe/clients/imported/one").unwrap(), one);
    assert_eq!(
        copy.versions("societe/clients/imported/one").unwrap().len(),
        versions + 1
    );
    let after: u32 = git(copy.root(), &["rev-list", "--count", "HEAD"])
        .trim()
        .parse()
        .unwrap();
    assert_eq!(after, commits.trim().parse::<u32>().unwrap() + 1);
    // Not inside itself, not over an entry that exists; nothing moves then.
    assert!(matches!(
        copy.rename_folder("societe", "societe/clients"),
        Err(Error::InvalidName { .. })
    ));
    copy.add("autre/imported/one", &one).unwrap();
    assert!(matches!(
        copy.rename_folder("autre", "societe/clients"),
        Err(Error::EntryExists { .. })
    ));
    assert!(copy.contains("autre/imported/one"));

    // Into a folder shared with someone: encrypted for them too.
    share::add(
        &copy,
        &gpg,
        "societe",
        camille_key.as_bytes(),
        &offered[0].fingerprint,
    )
    .unwrap();
    copy.rename_folder("autre", "societe/autre").unwrap();
    assert_eq!(copy.read("societe/autre/imported/one").unwrap(), one);
    let packets = run(Command::new("gpg")
        .args(["--batch", "--list-packets"])
        .arg(copy.root().join("societe/autre/imported/one.gpg")));
    assert_eq!(packets.matches(":pubkey enc packet:").count(), 2);

    // --- the other side: Camille receives the store
    let ada_key = here.join("ada-public.asc");
    gpg.export_public_key(&fingerprint, &ada_key).unwrap();
    assert!(gpg.export_public_key("0000000000000000", &ada_key).is_err());
    let theirs = here.join("camille-store");
    git(
        here,
        &[
            "clone",
            "-q",
            copy.root().to_str().unwrap(),
            theirs.to_str().unwrap(),
        ],
    );
    let theirs = Store::open(theirs).unwrap();
    // SAFETY: as above.
    unsafe { env::set_var("GNUPGHOME", &camille_home.0) };
    // Their key opens one folder, not the root: it has its place all the same.
    let report = health::inspect(theirs.root());
    assert_eq!(report.usable_keys.len(), 1);
    assert_eq!(theirs.read("societe/autre/imported/one").unwrap(), one);
    // They read, but cannot write before they have Ada's public key.
    let new = Secret::parse("p2");
    assert!(matches!(
        theirs.add("societe/new", &new),
        Err(Error::RecipientUnusable { .. })
    ));
    let count = share::add(
        &theirs,
        &gpg,
        "societe",
        &fs::read(&ada_key).unwrap(),
        &fingerprint,
    )
    .unwrap();
    assert_eq!(count, 0, "nothing to encrypt again");
    theirs.add("societe/new", &new).unwrap();
    // SAFETY: as above.
    unsafe { env::set_var("GNUPGHOME", &stranger.0) };
    assert_eq!(theirs.read("societe/new").unwrap().password, "p2");

    // --- a key made by Chjave
    let key = gpg
        .generate_key("Grace Example", "grace@example.com", Protection::None)
        .unwrap();
    assert_eq!(key.user_id, "Grace Example <grace@example.com>");
    assert!(gpg.has_secret_key(&key.fingerprint));
}
