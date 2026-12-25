//! The files kept with an entry, from one person and from two, with the
//! real `gpg` and `git` programs, and `pass` when it is there.
//!
//! One test on purpose: see `common`.

mod common;

use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

use chjave_core::attachment::{LIMIT, NewFile};
use chjave_core::change::Kind;
use chjave_core::gpg::Gpg;
use chjave_core::keys::KnownKeys;
use chjave_core::secret::Secret;
use chjave_core::store::Store;
use chjave_core::{Error, audit, share};
use common::{Someone, git, is_clean, last_message, only_our_git, sync};
use zeroize::Zeroizing;

fn file(name: &str, content: &[u8]) -> NewFile {
    NewFile {
        name: name.to_string(),
        content: Zeroizing::new(content.to_vec()),
        quarantine: None,
        replace: false,
    }
}

fn names(store: &Store, path: &str) -> Vec<String> {
    let files = store.attachments(path).unwrap();
    files.into_iter().map(|file| file.name).collect()
}

fn entries(store: &Store) -> Vec<String> {
    let entries = store.entries().unwrap();
    entries.into_iter().map(|entry| entry.path).collect()
}

fn read(store: &Store, path: &str, name: &str) -> Vec<u8> {
    store.read_attachment(path, name).unwrap().to_vec()
}

fn commits(folder: &Path) -> usize {
    let count = git(folder, &["rev-list", "--count", "HEAD"]);
    count.parse().unwrap()
}

/// Bytes no text holds, and more than a pipe does at once.
fn big() -> Vec<u8> {
    (0..3_000_000u32)
        .map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8)
        .collect()
}

#[test]
fn files_follow_their_entry() {
    let temporary = tempfile::tempdir().unwrap();
    let here = temporary.path();
    only_our_git();
    let gpg = Gpg::find().unwrap();
    let ada = Someone::new(here, "Ada");
    let nour = Someone::new(here, "Nour");
    let secret = Secret::parse;

    let store = ada.acts();
    let root = store.root().to_path_buf();
    store.add("clients/ovh", &secret("o1")).unwrap();
    store.add("clients/stripe", &secret("s1")).unwrap();

    // --- a file goes in and comes out as it was
    let contract = big();
    store
        .attach("clients/ovh", &[file("Contrat signé.pdf", &contract)])
        .unwrap();
    assert_eq!(
        last_message(&root),
        "Add file to clients/ovh: Contrat signé.pdf"
    );
    assert!(
        root.join("clients/ovh.files/Contrat signé.pdf.gpg")
            .is_file()
    );
    assert_eq!(read(store, "clients/ovh", "Contrat signé.pdf"), contract);
    // Whatever system wrote the name, and whatever its case.
    assert_eq!(
        read(store, "clients/ovh", "contrat signe\u{301}.PDF"),
        contract
    );
    if Command::new("pass").arg("version").output().is_ok() {
        let shown = Command::new("pass")
            .args(["show", "clients/ovh.files/Contrat signé.pdf"])
            .env("PASSWORD_STORE_DIR", &root)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert!(shown.status.success());
        assert!(shown.stdout == contract, "pass gives other bytes");
    }
    let out = here.join("out.pdf");
    store
        .save_attachment("clients/ovh", "Contrat signé.pdf", &out, false)
        .unwrap();
    assert!(fs::read(&out).unwrap() == contract);
    assert!(
        store
            .save_attachment("clients/ovh", "Contrat signé.pdf", &out, false)
            .is_err()
    );

    // --- names Git writes between quotes, or would take for a pattern
    let odd = [
        "a \"b\".txt",
        "[x]*.txt",
        "-rf",
        "x; y & z.p8",
        "été 🔑.txt",
    ];
    let several: Vec<NewFile> = odd.iter().map(|name| file(name, b"\0")).collect();
    store.attach("clients/stripe", &several).unwrap();
    assert_eq!(names(store, "clients/stripe").len(), odd.len());
    for name in odd {
        assert_eq!(read(store, "clients/stripe", name), b"\0", "{name}");
        let change = store.attachment_change("clients/stripe", name).unwrap();
        assert!(change.unwrap().message.starts_with("Add file to"));
    }
    let change = store.history(1, None).unwrap()[0].change();
    assert_eq!((change.kind, change.fields.len()), (Kind::FileAdded, 5));
    assert!(is_clean(&root));

    // --- what is refused changes nothing
    let before = commits(&root);
    let stripe = "clients/stripe";
    for name in ["../x", ".env", "a/b", ""] {
        let refused = store.attach(stripe, &[file("ok.txt", b"x"), file(name, b"x")]);
        assert!(
            matches!(refused, Err(Error::InvalidAttachmentName { .. })),
            "{name}"
        );
    }
    assert!(matches!(
        store.attach(stripe, &[file("[X]*.TXT", b"x")]),
        Err(Error::AttachmentExists { .. })
    ));
    assert!(matches!(
        store.attach(stripe, &[file("new", b"x"), file("New", b"x")]),
        Err(Error::AttachmentExists { .. })
    ));
    assert!(matches!(
        store.attach(stripe, &[file("big", &vec![0; LIMIT as usize + 1])]),
        Err(Error::AttachmentTooBig { .. })
    ));
    assert!(matches!(
        store.attach("clients/nobody", &[file("x", b"x")]),
        Err(Error::EntryNotFound { .. })
    ));
    assert_eq!(names(store, stripe).len(), odd.len());
    assert_eq!(commits(&root), before);

    // --- replaced, renamed, deleted
    let mut again = file("[x]*.txt", b"two");
    again.replace = true;
    store.attach(stripe, &[again]).unwrap();
    assert_eq!(read(store, stripe, "[x]*.txt"), b"two");
    assert_eq!(
        last_message(&root),
        "Replace file in clients/stripe: [x]*.txt"
    );
    store
        .rename_attachment(stripe, "[x]*.txt", "x.txt")
        .unwrap();
    assert_eq!(
        last_message(&root),
        "Rename file in clients/stripe: [x]*.txt / x.txt"
    );
    assert!(matches!(
        store.rename_attachment(stripe, "x.txt", "-RF"),
        Err(Error::AttachmentExists { .. })
    ));
    // Only the case.
    store.rename_attachment(stripe, "x.txt", "X.txt").unwrap();
    assert!(names(store, stripe).contains(&"X.txt".to_string()));
    assert_eq!(read(store, stripe, "X.txt"), b"two");
    assert!(is_clean(&root));
    let listed = git(&root, &["ls-files", "clients/stripe.files"]);
    assert!(listed.contains("/X.txt.gpg") && !listed.contains("/x.txt.gpg"));
    for name in names(store, stripe) {
        if name != "X.txt" {
            store.detach(stripe, &name).unwrap();
        }
    }
    assert_eq!(names(store, stripe), ["X.txt"]);
    assert!(is_clean(&root));

    // --- a file is not an entry
    assert_eq!(entries(store), ["clients/ovh", "clients/stripe"]);
    let hidden = "clients/ovh.files/Contrat signé.pdf";
    assert!(!store.contains(hidden));
    assert!(store.read(hidden).is_err());
    assert!(store.remove(hidden).is_err());
    assert!(store.add("clients/ovh.files/x", &secret("x")).is_err());
    assert!(
        store
            .rename("clients/ovh", "clients/stripe.files/x")
            .is_err()
    );
    assert!(store.remove_folder("clients/ovh.files").is_err());
    let report = audit::audit(store, 0).unwrap();
    assert_eq!(report.checked, 2);
    assert!(report.orphans.is_empty() && report.unreadable.is_empty());

    // --- the entry moves, its files with it, in one change
    let before = commits(&root);
    store.rename("clients/ovh", "hosting/ovh").unwrap();
    assert_eq!(commits(&root), before + 1);
    assert!(!root.join("clients/ovh.files").exists());
    assert_eq!(read(store, "hosting/ovh", "Contrat signé.pdf"), contract);
    // So does a folder; only entries are counted.
    let moved = store.rename_folder("hosting", "old/hosting").unwrap();
    assert_eq!(
        moved,
        [("hosting/ovh".to_string(), "old/hosting/ovh".to_string())]
    );
    assert_eq!(names(store, "old/hosting/ovh"), ["Contrat signé.pdf"]);
    assert!(is_clean(&root));

    // --- deleted and brought back, together
    let version = store.past("old/hosting/ovh").unwrap().remove(0);
    let before = commits(&root);
    store.remove("old/hosting/ovh").unwrap();
    assert_eq!(commits(&root), before + 1);
    assert!(!root.join("old").exists());
    store.bring_back("old/hosting/ovh", &version).unwrap();
    assert_eq!(commits(&root), before + 2);
    assert_eq!(last_message(&root), "Restore old/hosting/ovh");
    assert_eq!(
        read(store, "old/hosting/ovh", "Contrat signé.pdf"),
        contract
    );
    store.remove("old/hosting/ovh").unwrap();
    assert_eq!(
        store.undelete("old/hosting/ovh").unwrap(),
        ["old/hosting/ovh"]
    );
    assert_eq!(
        read(store, "old/hosting/ovh", "Contrat signé.pdf"),
        contract
    );
    // With their folder, too: each entry with its own.
    store.add("old/mon site", &secret("s")).unwrap();
    store
        .attach("old/mon site", &[file("codes: a.txt", b"1 2 3")])
        .unwrap();
    let both = ["old/hosting/ovh", "old/mon site"];
    assert_eq!(store.remove_folder("old").unwrap(), both);
    assert_eq!(store.lost_with("old").unwrap(), both);
    assert_eq!(store.undelete("old").unwrap(), both);
    assert_eq!(
        read(store, "old/hosting/ovh", "Contrat signé.pdf"),
        contract
    );
    assert_eq!(read(store, "old/mon site", "codes: a.txt"), b"1 2 3");
    let told = store.history(1, Some("old/mon site")).unwrap();
    assert_eq!(told[0].commit.message, "Restore old/mon site");
    store.remove("old/mon site").unwrap();
    assert!(is_clean(&root));

    // --- one file, deleted alone
    store
        .detach("old/hosting/ovh", "Contrat signé.pdf")
        .unwrap();
    assert!(names(store, "old/hosting/ovh").is_empty());
    store
        .undelete_attachment("old/hosting/ovh", "Contrat signé.pdf")
        .unwrap();
    assert_eq!(
        last_message(&root),
        "Add file to old/hosting/ovh: Contrat signé.pdf"
    );
    assert_eq!(
        read(store, "old/hosting/ovh", "Contrat signé.pdf"),
        contract
    );
    let again = store.undelete_attachment("old/hosting/ovh", "contrat signé.pdf");
    assert!(matches!(again, Err(Error::AttachmentExists { .. })));
    let never = store.undelete_attachment("old/hosting/ovh", "never.pdf");
    assert!(matches!(never, Err(Error::AttachmentNotFound { .. })));
    assert!(is_clean(&root));

    // --- everything comes back when the change cannot be recorded
    let lock = root.join(".git/index.lock");
    fs::write(&lock, "").unwrap();
    assert!(store.remove("old/hosting/ovh").is_err());
    assert!(store.rename("old/hosting/ovh", "ovh").is_err());
    assert!(store.attach("old/hosting/ovh", &[file("x", b"x")]).is_err());
    assert!(
        store
            .detach("old/hosting/ovh", "Contrat signé.pdf")
            .is_err()
    );
    fs::remove_file(&lock).unwrap();
    assert_eq!(names(store, "old/hosting/ovh"), ["Contrat signé.pdf"]);
    assert_eq!(
        read(store, "old/hosting/ovh", "Contrat signé.pdf"),
        contract
    );
    assert!(is_clean(&root));

    // --- files whose entry went away without them show, and are told
    git(&root, &["rm", "-q", "old/hosting/ovh.gpg"]);
    git(&root, &["commit", "-q", "-m", "By hand"]);
    let orphan = "old/hosting/ovh.files/Contrat signé.pdf";
    assert!(entries(store).contains(&orphan.to_string()));
    let report = audit::audit(store, 0).unwrap();
    assert_eq!(report.orphans, [orphan]);
    assert!(report.weak.iter().all(|weak| weak.path != orphan));
    // They come back with their entry.
    store.add("old/hosting/ovh", &secret("o3")).unwrap();
    assert_eq!(entries(store), ["clients/stripe", "old/hosting/ovh"]);
    assert_eq!(
        read(store, "old/hosting/ovh", "Contrat signé.pdf"),
        contract
    );

    // --- to a shared folder: encrypted again for its readers
    store.rename("old/hosting/ovh", "acme/ovh").unwrap();
    store.create_space("acme", &[]).unwrap();
    let acme = root.join("acme");
    assert!(is_clean(&acme) && is_clean(&root));
    let remote = here.join("acme.git");
    let address = remote.to_str().unwrap();
    git(here, &["init", "-q", "--bare", "-b", "main", address]);
    share::leave_key(store, &gpg, "acme", &ada.fingerprint).unwrap();
    store.connect_space("acme", address).unwrap();
    let theirs = nour.acts();
    share::join_space(theirs, &gpg, address, "team").unwrap();
    assert_eq!(entries(theirs), ["team/ovh"]);
    assert_eq!(names(theirs, "team/ovh"), ["Contrat signé.pdf"]);
    assert!(
        theirs
            .read_attachment("team/ovh", "Contrat signé.pdf")
            .is_err()
    );
    sync(theirs);
    let store = ada.acts();
    sync(store);
    let request = share::door(store, &KnownKeys::from(&gpg), "acme")
        .unwrap()
        .requests
        .remove(0);
    let count = share::add(store, &gpg, "acme", &request.data, &request.key.fingerprint).unwrap();
    assert_eq!(count, 1, "entries only");
    store.rename("clients/stripe", "acme/stripe").unwrap();
    sync(store);
    let theirs = nour.acts();
    sync(theirs);
    assert_eq!(read(theirs, "team/ovh", "Contrat signé.pdf"), contract);
    assert_eq!(read(theirs, "team/stripe", "X.txt"), b"two");
    let to_check = share::door(theirs, &KnownKeys::from(&gpg), "team")
        .unwrap()
        .to_check
        .remove(0);
    share::add(theirs, &gpg, "team", &to_check.data, &ada.fingerprint).unwrap();

    // --- what came from the internet says so when it comes out, even after
    // it was encrypted again
    #[cfg(target_os = "macos")]
    {
        let store = ada.acts();
        let mut setup = file("setup.pkg", b"x");
        setup.quarantine = Some(b"0081;0;Safari;".to_vec());
        store.add("tool", &secret("t")).unwrap();
        store.attach("tool", &[setup]).unwrap();
        store.rename("tool", "acme/tool").unwrap();
        let out = here.join("setup.pkg");
        store
            .save_attachment("acme/tool", "setup.pkg", &out, false)
            .unwrap();
        let mark = Command::new("xattr")
            .args(["-p", "com.apple.quarantine"])
            .arg(&out)
            .output()
            .unwrap();
        assert!(String::from_utf8_lossy(&mark.stdout).starts_with("0081;"));
        store.remove("acme/tool").unwrap();
    }

    // --- both add, both replace, one deletes: nobody has to choose
    let store = ada.acts();
    let mut mine = file("X.txt", b"from Ada");
    mine.replace = true;
    store
        .attach("acme/stripe", &[file("codes.txt", b"Ada's"), mine])
        .unwrap();
    store.detach("acme/ovh", "Contrat signé.pdf").unwrap();
    sync(store);
    let theirs = nour.acts();
    let mut other = file("X.txt", b"from Nour");
    other.replace = true;
    let mut signed = file("Contrat signé.pdf", b"signed");
    signed.replace = true;
    theirs
        .attach("team/stripe", &[file("codes.txt", b"Nour's"), other])
        .unwrap();
    theirs.attach("team/ovh", &[signed]).unwrap();
    let results = theirs.sync().unwrap();
    assert!(results[0].1.is_ok(), "{:?}", results[0].1);
    assert!(theirs.conflicts().unwrap().is_empty());
    let check = |store: &Store, stripe: &str, ovh: &str| {
        assert_eq!(
            names(store, stripe),
            ["codes (2).txt", "codes.txt", "X (2).txt", "X.txt"]
        );
        assert_eq!(read(store, stripe, "codes.txt"), b"Ada's");
        assert_eq!(read(store, stripe, "codes (2).txt"), b"Nour's");
        assert_eq!(read(store, stripe, "X.txt"), b"from Ada");
        assert_eq!(read(store, stripe, "X (2).txt"), b"from Nour");
        // Changed on one side, deleted on the other: it stays.
        assert_eq!(read(store, ovh, "Contrat signé.pdf"), b"signed");
    };
    check(theirs, "team/stripe", "team/ovh");
    assert!(is_clean(&theirs.root().join("team")));
    let store = ada.acts();
    sync(store);
    check(store, "acme/stripe", "acme/ovh");

    // --- a conflict on the entry too: only that one is asked
    store
        .update("acme/ovh", &secret("ada"), &["password"])
        .unwrap();
    store.attach("acme/ovh", &[file("n.txt", b"1")]).unwrap();
    sync(store);
    let theirs = nour.acts();
    theirs
        .update("team/ovh", &secret("nour"), &["password"])
        .unwrap();
    theirs.attach("team/ovh", &[file("n.txt", b"1")]).unwrap();
    assert!(matches!(theirs.sync().unwrap()[0].1, Err(Error::Conflict)));
    let conflicts = theirs.conflicts().unwrap();
    assert_eq!(conflicts.len(), 1);
    assert_eq!(conflicts[0].path, "team/ovh");
    theirs
        .settle(&[("team/ovh".to_string(), Some(secret("both")))])
        .unwrap();
    assert_eq!(last_message(&theirs.root().join("team")), "Settle ovh");
    sync(theirs);
    // The same content on both sides is one file.
    assert_eq!(names(theirs, "team/ovh"), ["Contrat signé.pdf", "n.txt"]);
    assert_eq!(read(theirs, "team/ovh", "n.txt"), b"1");

    // --- Nour is taken off: the files too are no longer theirs
    let store = ada.acts();
    sync(store);
    share::remove(store, &gpg, "acme", &nour.fingerprint, &[]).unwrap();
    sync(store);
    assert_eq!(read(store, "acme/ovh", "n.txt"), b"1");
    let theirs = nour.acts();
    sync(theirs);
    assert!(theirs.read_attachment("team/ovh", "n.txt").is_err());

    // --- the space is renamed: its entries are counted without their files
    let store = ada.acts();
    let moved = store.rename_folder("acme", "company").unwrap();
    assert_eq!(moved.len(), 2);
    assert_eq!(names(store, "company/ovh").len(), 2);

    // --- the history of an entry tells what happened to its files
    let told: Vec<String> = store
        .history(50, Some("company/ovh"))
        .unwrap()
        .iter()
        .map(|event| event.commit.message.clone())
        .collect();
    assert!(told.contains(&"Add file to ovh: n.txt".to_string()));
    assert!(told.contains(&"Remove file from ovh: Contrat signé.pdf".to_string()));
    let unique: std::collections::HashSet<_> = store
        .history(50, Some("company/ovh"))
        .unwrap()
        .into_iter()
        .map(|event| event.commit.id)
        .collect();
    assert_eq!(unique.len(), told.len());
}
