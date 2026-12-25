//! A folder shared through its own repository, from both sides, with the
//! real `gpg` and `git` programs. Everything is made for the occasion in a
//! temporary folder.
//!
//! One test on purpose: it sets environment variables, shared by the whole
//! process.

mod common;

use std::fs;

use chjave_core::gpg::Gpg;
use chjave_core::keys::KnownKeys;
use chjave_core::secret::Secret;
use chjave_core::store::Store;
use chjave_core::{Error, audit, share};
use common::{Someone, git, is_clean, last_message, only_our_git, sync};

#[test]
fn a_folder_shared_through_its_own_repository() {
    let temporary = tempfile::tempdir().unwrap();
    let here = temporary.path();
    only_our_git();
    let gpg = Gpg::find().unwrap();
    let door =
        |store: &Store, folder: &str| share::door(store, &KnownKeys::from(&gpg), folder).unwrap();
    let ada = Someone::new(here, "Ada");
    let nour = Someone::new(here, "Nour");

    // --- Ada has a store, with a folder to share and another that is private
    let store = ada.acts();
    let secret = Secret::parse;
    store.add("private/bank", &secret("b1")).unwrap();
    store.add("acme/clients/ovh", &secret("o1")).unwrap();
    store
        .update("acme/clients/ovh", &secret("o2"), &["password"])
        .unwrap();
    fs::write(store.root().join("acme/.DS_Store"), "x").unwrap();

    // If the store cannot stop following the folder, nothing changes.
    let lock = store.root().join(".git/index.lock");
    fs::write(&lock, "").unwrap();
    assert!(store.create_space("acme", &[]).is_err());
    fs::remove_file(&lock).unwrap();
    assert!(!store.root().join("acme/.git").exists());
    assert!(!store.root().join("acme/.gpg-id").exists());
    assert!(!store.root().join(".gitignore").exists());
    fs::remove_file(store.root().join("acme/.DS_Store")).unwrap();
    assert!(is_clean(store.root()));

    // --- the folder gets its own repository
    store.create_space("acme", &[]).unwrap();
    let acme = store.root().join("acme");
    assert_eq!(store.space_folders().unwrap(), ["acme"]);
    assert!(is_clean(store.root()) && is_clean(&acme));
    assert_eq!(git(store.root(), &["ls-files", "acme"]), "");
    assert_eq!(git(&acme, &["ls-files"]), ".gpg-id\nclients/ovh.gpg");
    assert_eq!(git(&acme, &["rev-list", "--count", "HEAD"]), "1");
    // Its past is still there for Ada, once.
    let versions = store.versions("acme/clients/ovh").unwrap();
    assert_eq!(versions.len(), 2);
    let oldest = versions.last().unwrap();
    let old = store.read_version(&oldest.path, &oldest.commit.id).unwrap();
    assert_eq!(old.password, "o1");

    // One level of sharing.
    for folder in ["acme", "acme/clients"] {
        assert!(matches!(
            store.create_space(folder, &[]),
            Err(Error::SpaceOverlap { .. })
        ));
    }
    assert!(matches!(
        store.create_space("", &[]),
        Err(Error::InvalidName { .. })
    ));

    // --- each change goes to the repository of its folder
    store.add("acme/dev/key", &secret("k1")).unwrap();
    assert_eq!(last_message(&acme), "Add dev/key");
    store.add("private/shop", &secret("s1")).unwrap();
    assert_eq!(last_message(store.root()), "Add private/shop");
    assert_eq!(last_message(&acme), "Add dev/key");
    let changes: Vec<String> = store
        .history(20, None)
        .unwrap()
        .iter()
        .map(|event| event.change().path)
        .collect();
    assert!(changes.contains(&"acme/dev/key".to_string()));
    assert!(changes.contains(&"private/shop".to_string()));

    // From one to the other: the shared side never learns the private name.
    store.rename("private/shop", "acme/shop").unwrap();
    assert_eq!(last_message(&acme), "Add shop");
    assert_eq!(last_message(store.root()), "Remove private/shop");
    assert_eq!(store.read("acme/shop").unwrap().password, "s1");
    store.add("attic/a", &secret("a1")).unwrap();
    store.add("attic/b", &secret("b1")).unwrap();
    assert_eq!(store.rename_folder("attic", "acme/moved").unwrap().len(), 2);
    assert_eq!(last_message(&acme), "Add moved");
    assert!(is_clean(store.root()) && is_clean(&acme));
    let told = git(&acme, &["log", "--format=%B", "--name-only"]);
    assert!(
        !told.contains("private") && !told.contains("attic"),
        "{told}"
    );

    // --- a remote for it
    let remote = here.join("acme.git");
    let address = remote.to_str().unwrap();
    git(here, &["init", "-q", "--bare", "-b", "main", address]);
    assert!(share::leave_key(store, &gpg, "acme", &ada.fingerprint).unwrap());
    assert!(!share::leave_key(store, &gpg, "acme", &ada.fingerprint).unwrap());
    store.connect_space("acme", address).unwrap();
    assert!(matches!(
        store.connect_space("acme", address),
        Err(Error::RemoteNotEmpty)
    ));
    // The refusal left the link as it was.
    assert!(store.unsent().unwrap().is_empty());

    // --- Nour joins, under another name
    let theirs = nour.acts();
    let empty = here.join("empty.git");
    git(here, &["init", "-q", "--bare", empty.to_str().unwrap()]);
    assert!(theirs.join_space(empty.to_str().unwrap(), "work").is_err());
    share::join_space(theirs, &gpg, address, "work/team").unwrap();
    assert!(is_clean(theirs.root()));
    assert!(matches!(
        theirs.join_space(address, "work/team"),
        Err(Error::SpaceOverlap { .. })
    ));
    let hidden: Vec<String> = fs::read_dir(theirs.root())
        .unwrap()
        .map(|item| item.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.starts_with(".chjave"))
        .collect();
    assert!(hidden.is_empty(), "{hidden:?}");
    // The names are there; reading them is Ada's decision.
    assert!(theirs.contains("work/team/clients/ovh"));
    assert!(theirs.read("work/team/clients/ovh").is_err());
    assert!(!share::leave_key(theirs, &gpg, "work/team", &nour.fingerprint).unwrap());
    let waiting = door(theirs, "work/team");
    assert_eq!(
        waiting.yours_waiting.map(|key| key.fingerprint),
        Some(nour.fingerprint.clone())
    );
    assert!(waiting.requests.is_empty());
    sync(theirs);

    // --- Ada sees the request, checks the key, accepts
    let store = ada.acts();
    sync(store);
    let share::Door {
        requests, to_check, ..
    } = door(store, "acme");
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].key.fingerprint, nour.fingerprint);
    assert!(to_check.is_empty());
    let count = share::add(
        store,
        &gpg,
        "acme",
        &requests[0].data,
        &requests[0].key.fingerprint,
    )
    .unwrap();
    assert_eq!(count, 5);
    assert_eq!(last_message(&acme), "Share / with Nour");
    assert_eq!(door(store, "acme"), share::Door::default());
    sync(store);

    // --- Nour reads; to write, Ada's key is in the folder, to be checked
    let theirs = nour.acts();
    sync(theirs);
    assert_eq!(theirs.read("work/team/clients/ovh").unwrap().password, "o2");
    assert!(matches!(
        theirs.add("work/team/dev/new", &secret("n1")),
        Err(Error::RecipientUnusable { .. })
    ));
    let to_check = door(theirs, "work/team").to_check;
    assert_eq!(to_check.len(), 1);
    assert_eq!(to_check[0].key.fingerprint, ada.fingerprint);
    let count = share::add(
        theirs,
        &gpg,
        "work/team",
        &to_check[0].data,
        &ada.fingerprint,
    )
    .unwrap();
    assert_eq!(count, 0);
    theirs.add("work/team/dev/new", &secret("n1")).unwrap();
    theirs.add("mine", &secret("m1")).unwrap();
    // The folder around a shared one tells what happens in it.
    let last = theirs.history(1, Some("work")).unwrap();
    assert_eq!(last[0].change().path, "work/team/dev/new");
    sync(theirs);

    // --- Ada receives it, under her own name for the folder
    let store = ada.acts();
    let received = store.sync().unwrap();
    assert_eq!(received.len(), 1, "the store itself has no remote");
    assert_eq!(received[0].0, "acme");
    assert_eq!(received[0].1.as_ref().unwrap().received.len(), 1);
    assert_eq!(store.read("acme/dev/new").unwrap().password, "n1");

    // --- both change the same entry
    store
        .update("acme/clients/ovh", &secret("ada"), &["password"])
        .unwrap();
    sync(store);
    let theirs = nour.acts();
    theirs
        .update("work/team/clients/ovh", &secret("nour"), &["password"])
        .unwrap();
    let results = theirs.sync().unwrap();
    assert!(matches!(results[0].1, Err(Error::Conflict)));
    let conflicts = theirs.conflicts().unwrap();
    assert_eq!(conflicts.len(), 1);
    assert_eq!(conflicts[0].path, "work/team/clients/ovh");
    let ada_side = conflicts[0].theirs.clone().unwrap();
    assert_eq!(
        theirs
            .read_version(&conflicts[0].path, &ada_side.tip)
            .unwrap()
            .password,
        "ada"
    );
    theirs
        .settle(&[(conflicts[0].path.clone(), Some(secret("both")))])
        .unwrap();
    assert_eq!(
        last_message(&theirs.root().join("work/team")),
        "Settle clients/ovh"
    );
    sync(theirs);

    // --- Ada renames the folder at home: nobody else sees it
    let store = ada.acts();
    sync(store);
    assert_eq!(store.read("acme/clients/ovh").unwrap().password, "both");
    let before = git(&acme, &["rev-parse", "HEAD"]);
    let moved = store.rename_folder("acme", "company").unwrap();
    assert!(moved.contains(&(
        "acme/clients/ovh".to_string(),
        "company/clients/ovh".to_string()
    )));
    let company = store.root().join("company");
    assert_eq!(git(&company, &["rev-parse", "HEAD"]), before);
    assert_eq!(last_message(store.root()), "Rename acme to company");
    assert!(is_clean(store.root()) && is_clean(&company));
    // A folder that holds a shared one stays where it is.
    let theirs = nour.acts();
    assert!(matches!(
        theirs.rename_folder("work", "job"),
        Err(Error::SpaceOverlap { .. })
    ));

    // --- Nour is taken off: the passwords to change are named
    let store = ada.acts();
    let to_change = ["company/clients/ovh".to_string()];
    share::remove(store, &gpg, "company", &nour.fingerprint, &to_change).unwrap();
    let body = git(&company, &["log", "-1", "--format=%B"]);
    assert_eq!(body, "Unshare / from Nour\n\nChange clients/ovh");
    let report = audit::audit(store, 0).unwrap();
    assert_eq!(report.to_change.len(), 1);
    assert_eq!(report.to_change[0].path, "company/clients/ovh");
    assert!(door(store, "company").requests.is_empty());
    sync(store);

    // --- and leaves, once nothing of theirs would be lost
    let theirs = nour.acts();
    sync(theirs);
    fs::write(theirs.root().join("work/team/draft.gpg"), "x").unwrap();
    assert!(matches!(
        theirs.leave_space("work/team"),
        Err(Error::Unsent)
    ));
    fs::remove_file(theirs.root().join("work/team/draft.gpg")).unwrap();
    // The remote is asked: it may be gone, and this the last copy.
    let elsewhere = remote.with_extension("moved");
    fs::rename(&remote, &elsewhere).unwrap();
    assert!(matches!(
        theirs.leave_space("work/team"),
        Err(Error::AccessDenied { .. })
    ));
    assert!(theirs.contains("work/team/clients/ovh"));
    // One that does not answer keeps no other from being exchanged.
    let personal = here.join("nour.git");
    let personal = personal.to_str().unwrap();
    git(here, &["init", "-q", "--bare", "-b", "main", personal]);
    theirs.repository().unwrap().connect(personal).unwrap();
    theirs.add("late", &secret("l1")).unwrap();
    let results = theirs.sync().unwrap();
    assert_eq!((results[0].0.as_str(), results.len()), ("", 2));
    assert_eq!(results[0].1.as_ref().unwrap().sent.len(), 1);
    assert!(matches!(results[1].1, Err(Error::AccessDenied { .. })));
    fs::rename(&elsewhere, &remote).unwrap();
    theirs.leave_space("work/team").unwrap();
    assert!(!theirs.root().join("work").exists());
    assert!(theirs.contains("mine"));
    assert!(is_clean(theirs.root()));
    assert!(theirs.space_folders().unwrap().is_empty());
}
