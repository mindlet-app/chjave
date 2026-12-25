//! A shared folder on the iPhone: Ada has a Mac (`gpg` and `git`) and an
//! iPhone (OpenPGP and Git in this process), Nour only an iPhone. They join,
//! check each other's key, write and leave, on remotes made for the occasion
//! in a temporary folder.
//!
//! One test on purpose: it sets environment variables, shared by the whole
//! process.

#![cfg(feature = "native")]

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;

use chjave_core::backend::Backend;
use chjave_core::crypto::Crypto;
use chjave_core::git::{Access, Repository};
use chjave_core::gpg::{Gpg, Protection};
use chjave_core::keys::{Keys, KnownKeys};
use chjave_core::openpgp::Keyring;
use chjave_core::secret::Secret;
use chjave_core::store::Store;
use chjave_core::{Error, share};

/// Stops the GnuPG agent of the test when dropped.
struct Agent(PathBuf);

impl Drop for Agent {
    fn drop(&mut self) {
        let _ = Command::new("gpgconf")
            .arg("--homedir")
            .arg(&self.0)
            .args(["--kill", "all"])
            .stderr(Stdio::null())
            .status();
    }
}

fn run(program: &str, folder: &Path, arguments: &[&str]) -> String {
    let output = Command::new(program)
        .current_dir(folder)
        .args(arguments)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{program} {arguments:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// An iPhone: its keys, and a store cloned from `remote`.
fn iphone(here: &Path, name: &str, export: &str, remote: &str) -> (Arc<Keyring>, Store) {
    let keyring = Arc::new(Keyring::new());
    keyring.import_secret_keys(export.as_bytes()).unwrap();
    keyring.unlock("").unwrap();
    let access = Arc::new(Access {
        author: Some((format!("{name} on the iPhone"), "me@example.com".into())),
        ..Access::default()
    });
    let root = here.join(format!("{name}-iphone"));
    Repository::clone_with(remote, &root, Arc::clone(&access)).unwrap();
    let crypto: Arc<dyn Crypto> = keyring.clone();
    let store = Store::open_with(&root, Backend::native(crypto, access)).unwrap();
    (keyring, store)
}

/// Every sync went well.
fn sync(store: &Store) {
    for (space, result) in store.sync().unwrap() {
        result.unwrap_or_else(|error| panic!("{space}: {error}"));
    }
}

fn pending(store: &Store) -> u32 {
    store.repository().unwrap().status().unwrap().uncommitted
}

#[test]
fn a_shared_folder_on_the_iphone() {
    let sandbox = tempfile::tempdir().unwrap();
    let here = sandbox.path();
    let home = here.join("gnupg");
    fs::create_dir_all(&home).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&home, fs::Permissions::from_mode(0o700)).unwrap();
    }
    // SAFETY: this process runs one test, on one thread. HOME too: libgit2
    // reads the Git settings of the person there.
    unsafe {
        env::set_var("HOME", here);
        env::set_var("GNUPGHOME", &home);
        env::set_var("GIT_CONFIG_GLOBAL", "/dev/null");
        env::set_var("GIT_CONFIG_NOSYSTEM", "1");
        for role in ["AUTHOR", "COMMITTER"] {
            env::set_var(format!("GIT_{role}_NAME"), "Ada on the Mac");
            env::set_var(format!("GIT_{role}_EMAIL"), "ada@example.com");
        }
    }
    let _agent = Agent(home);
    let gpg = Gpg::find().unwrap();
    let person = |name: &str| {
        let address = format!("{}@example.com", name.to_lowercase());
        let key = gpg.generate_key(name, &address, Protection::None).unwrap();
        let export = run(
            "gpg",
            here,
            &[
                "--batch",
                "--armor",
                "--export-secret-keys",
                &key.fingerprint,
            ],
        );
        (key.fingerprint, export)
    };
    let (ada, ada_export) = person("Ada");
    let (nour, nour_export) = person("Nour");
    let bare = |name: &str| {
        let remote = here.join(name).to_str().unwrap().to_string();
        run(
            "git",
            here,
            &["init", "-q", "--bare", "-b", "main", &remote],
        );
        remote
    };
    let secret = Secret::parse;
    let door = |store: &Store, keys: &Arc<Keyring>, folder: &str| {
        let keys: Arc<dyn Keys> = keys.clone();
        share::door(store, &keys.into(), folder).unwrap()
    };

    // --- Ada's Mac: a store on its remote, and a folder shared on another
    let mac = Store::create(here.join("mac"), std::slice::from_ref(&ada), true).unwrap();
    mac.add("private/bank", &secret("b1")).unwrap();
    mac.add("acme/clients/ovh", &secret("o1")).unwrap();
    share::open_space(&mac, &gpg, "acme").unwrap();
    let acme = bare("acme.git");
    mac.connect_space("acme", &acme).unwrap();
    let personal = bare("ada.git");
    mac.repository().unwrap().connect(&personal).unwrap();

    // --- her iPhone knows that a space is missing, and joins it
    let (ada_keys, phone) = iphone(here, "ada", &ada_export, &personal);
    assert_eq!(phone.absent_spaces().unwrap(), ["acme"]);
    assert!(!phone.contains("acme/clients/ovh"));
    share::join_space(&phone, &*ada_keys, &acme, "acme").unwrap();
    assert!(phone.absent_spaces().unwrap().is_empty());
    assert_eq!(phone.space_folders().unwrap(), ["acme"]);
    // Her key was there since the folder was shared: nothing to ask.
    assert_eq!(door(&phone, &ada_keys, "acme"), share::Door::default());
    assert_eq!(phone.read("acme/clients/ovh").unwrap().password, "o1");
    phone.add("acme/dev/api", &secret("a1")).unwrap();
    sync(&phone);
    sync(&mac);
    assert_eq!(mac.read("acme/dev/api").unwrap().password, "a1");
    assert_eq!(pending(&phone), 0);

    // --- Nour joins from an iPhone: the names, not the secrets
    let nour_mac = Store::create(here.join("nour"), std::slice::from_ref(&nour), true).unwrap();
    let nour_personal = bare("nour.git");
    nour_mac
        .repository()
        .unwrap()
        .connect(&nour_personal)
        .unwrap();
    let (nour_keys, hers) = iphone(here, "nour", &nour_export, &nour_personal);
    share::join_space(&hers, &*nour_keys, &acme, "work").unwrap();
    assert!(hers.contains("work/clients/ovh"));
    assert!(matches!(
        hers.read("work/clients/ovh"),
        Err(Error::KeyMissing { .. })
    ));
    let waiting = door(&hers, &nour_keys, "work");
    assert_eq!(waiting.yours_waiting.unwrap().fingerprint, nour);
    assert!(waiting.requests.is_empty());
    sync(&hers);

    // GnuPG reads the key this process wrote.
    sync(&mac);
    // This GnuPG made both keys: for it, Nour is the person who waits.
    let seen = share::door(&mac, &KnownKeys::from(&gpg), "acme")
        .unwrap()
        .yours_waiting
        .unwrap();
    assert_eq!(seen.fingerprint, nour);
    assert_eq!(seen.user_id, "Nour <nour@example.com>");

    // --- Ada accepts from her iPhone
    sync(&phone);
    let requests = door(&phone, &ada_keys, "acme").requests;
    assert_eq!(requests.len(), 1);
    assert!(matches!(
        share::add(&phone, &*ada_keys, "acme", &requests[0].data, &ada),
        Err(Error::NoKeyFound)
    ));
    let count = share::add(&phone, &*ada_keys, "acme", &requests[0].data, &nour).unwrap();
    assert_eq!(count, 2);
    assert_eq!(ada_keys.public_keys().unwrap().len(), 2);
    sync(&phone);

    // --- Nour reads. To write, Ada's key is there, to be checked.
    sync(&hers);
    assert_eq!(hers.read("work/dev/api").unwrap().password, "a1");
    assert!(matches!(
        hers.add("work/dev/new", &secret("n1")),
        Err(Error::PublicKeyMissing { .. })
    ));
    let to_check = door(&hers, &nour_keys, "work").to_check;
    assert_eq!(to_check.len(), 1);
    assert_eq!(to_check[0].key.fingerprint, ada);
    let count = share::add(&hers, &*nour_keys, "work", &to_check[0].data, &ada).unwrap();
    assert_eq!(count, 0, "she reads already: nothing to encrypt again");
    assert!(door(&hers, &nour_keys, "work").to_check.is_empty());
    hers.add("work/dev/new", &secret("n1")).unwrap();
    sync(&hers);
    sync(&mac);
    assert_eq!(mac.read("acme/dev/new").unwrap().password, "n1");
    // The key kept for the next launch is the one that was checked.
    let kept = nour_keys.public_key_text(&ada).unwrap();
    assert_eq!(nour_keys.read_keys(&kept).unwrap()[0].fingerprint, ada);

    // --- a remote that does not answer keeps no other waiting
    let away = here.join("acme-away.git");
    fs::rename(&acme, &away).unwrap();
    hers.add("mine", &secret("m1")).unwrap();
    hers.add("work/dev/late", &secret("l1")).unwrap();
    let results = hers.sync().unwrap();
    assert_eq!(results.len(), 2);
    assert_eq!(results[0].1.as_ref().unwrap().sent.len(), 1);
    assert!(results[1].1.is_err());

    // --- nobody leaves with something unsent: the remote is asked first
    assert!(hers.leave_space("work").is_err());
    assert!(hers.contains("work/dev/late"));
    fs::rename(&away, &acme).unwrap();
    sync(&hers);
    hers.leave_space("work").unwrap();
    assert!(!hers.contains("work/clients/ovh"));
    assert!(hers.contains("mine"));

    // --- off the iPhone, the folder stays on the Mac, and out of the store
    sync(&phone);
    phone.leave_space("acme").unwrap();
    sync(&phone);
    sync(&mac);
    let ignored = fs::read_to_string(mac.root().join(".gitignore")).unwrap_or_default();
    assert!(!ignored.contains("acme"));
    assert_eq!(pending(&mac), 0);
    assert_eq!(mac.read("acme/clients/ovh").unwrap().password, "o1");
    // A folder of the same name can then be anyone's: nothing hides it.
    phone.add("acme/mine", &secret("p1")).unwrap();
    assert_eq!(phone.unsent().unwrap().len(), 1);
}
