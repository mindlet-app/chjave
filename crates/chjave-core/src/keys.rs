//! Who holds the keys of people, as sharing a folder needs it.
//!
//! On the Mac and in the command line that is GnuPG, with its keyring and
//! its signatures. On the iPhone, which has no GnuPG, it is the
//! `openpgp::Keyring` of this process (feature `native`). [`crate::share`]
//! asks both the same questions.

use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::sync::Arc;

use crate::error::Result;
use crate::gpg::{Gpg, Key};

pub trait Keys {
    /// Every public key known here, those of the person included.
    fn public_keys(&self) -> Result<Vec<Key>>;

    /// The keys whose private half is here: the person's own.
    fn secret_keys(&self) -> Result<Vec<Key>>;

    /// The public key `key` (a fingerprint, an id, an address), if it is
    /// known here.
    fn public_key(&self, key: &str) -> Option<Key>;

    /// True if the private half of `key` is here: it is the person's own.
    fn has_secret_key(&self, key: &str) -> bool;

    /// The public key `fingerprint`, as text to give to someone.
    fn public_key_text(&self, fingerprint: &str) -> Result<Vec<u8>>;

    /// The keys in an exported public key, read without keeping them.
    fn read_keys(&self, data: &[u8]) -> Result<Vec<Key>>;

    /// Keeps the key `fingerprint` found in `data`, to encrypt for it from
    /// now on. Only once its owner read the fingerprint aloud.
    fn trust(&self, data: &[u8], fingerprint: &str) -> Result<()>;

    /// When each of these keys was checked with its owner, Unix time, by
    /// fingerprint. Those for which it is written nowhere are left out.
    fn certified(&self, fingerprints: &[&str]) -> HashMap<String, u64>;
}

impl Keys for Gpg {
    fn public_keys(&self) -> Result<Vec<Key>> {
        Gpg::public_keys(self)
    }

    fn secret_keys(&self) -> Result<Vec<Key>> {
        Gpg::secret_keys(self)
    }

    fn public_key(&self, key: &str) -> Option<Key> {
        Gpg::public_key(self, key)
    }

    fn has_secret_key(&self, key: &str) -> bool {
        Gpg::has_secret_key(self, key)
    }

    fn public_key_text(&self, fingerprint: &str) -> Result<Vec<u8>> {
        Gpg::public_key_text(self, fingerprint)
    }

    fn read_keys(&self, data: &[u8]) -> Result<Vec<Key>> {
        Gpg::read_keys(self, data)
    }

    /// GnuPG learns the key, and records that you checked it: it encrypts
    /// for no key that nobody vouches for.
    fn trust(&self, data: &[u8], fingerprint: &str) -> Result<()> {
        self.import_public(data)?;
        if Gpg::certified(self, &[fingerprint]).is_empty()
            && !Gpg::has_secret_key(self, fingerprint)
        {
            self.certify(fingerprint)?;
        }
        Ok(())
    }

    fn certified(&self, fingerprints: &[&str]) -> HashMap<String, u64> {
        Gpg::certified(self, fingerprints)
    }
}

/// The keys known here, as a screen or a command needs them: about several
/// people, for a moment.
///
/// GnuPG is a program, and each question starts it again. Here it lists its
/// keys once, the first time one is needed, and is asked again only for what
/// that list does not say. A key learned later is not seen: read it again.
#[derive(Default)]
pub struct KnownKeys {
    /// None when there is nobody to ask: no key is known.
    keys: Option<Arc<dyn Keys>>,
    public: OnceCell<Vec<Key>>,
    own: OnceCell<Vec<Key>>,
    asked: RefCell<HashMap<String, Option<Key>>>,
}

impl From<Arc<dyn Keys>> for KnownKeys {
    fn from(keys: Arc<dyn Keys>) -> Self {
        Self {
            keys: Some(keys),
            ..Self::default()
        }
    }
}

impl From<&Gpg> for KnownKeys {
    fn from(gpg: &Gpg) -> Self {
        let keys: Arc<dyn Keys> = Arc::new(gpg.clone());
        keys.into()
    }
}

impl KnownKeys {
    /// Those of GnuPG, or none at all without GnuPG.
    pub fn of_gnupg() -> Self {
        Gpg::find().map(|gpg| Self::from(&gpg)).unwrap_or_default()
    }

    /// The key a line of `.gpg-id` means.
    pub fn find(&self, line: &str) -> Option<Key> {
        self.listed(line).cloned().or_else(|| self.ask(line))
    }

    /// The same, for the lines Chjave writes: a fingerprint, the end of one,
    /// an address. Costs nothing once the keys are listed.
    pub(crate) fn listed(&self, line: &str) -> Option<&Key> {
        self.public().iter().find(|key| names(line, key))
    }

    /// The same, for the others: GnuPG also takes the id of a subkey, or a
    /// part of a name.
    pub(crate) fn ask(&self, line: &str) -> Option<Key> {
        let keys = self.keys.as_ref()?;
        self.asked
            .borrow_mut()
            .entry(line.to_string())
            .or_insert_with(|| keys.public_key(line))
            .clone()
    }

    pub fn is_known(&self, key: &Key) -> bool {
        has(self.public(), key)
    }

    /// True if the private half of `key` is here.
    pub fn is_mine(&self, key: &Key) -> bool {
        has(self.own(), key)
    }

    /// See [`Keys::certified`].
    pub(crate) fn certified(&self, fingerprints: &[&str]) -> HashMap<String, u64> {
        match &self.keys {
            Some(keys) if !fingerprints.is_empty() => keys.certified(fingerprints),
            _ => HashMap::new(),
        }
    }

    /// The one key in an exported key. None when it cannot be read, or when
    /// it holds several: nobody could say which one is meant.
    pub(crate) fn read_one(&self, data: &[u8]) -> Option<Key> {
        let read = self.keys.as_ref()?.read_keys(data).ok()?;
        let [key] = <[Key; 1]>::try_from(read).ok()?;
        Some(key)
    }

    fn public(&self) -> &[Key] {
        self.public
            .get_or_init(|| self.list(|keys| keys.public_keys()))
    }

    fn own(&self) -> &[Key] {
        self.own
            .get_or_init(|| self.list(|keys| keys.secret_keys()))
    }

    fn list(&self, which: impl Fn(&dyn Keys) -> Result<Vec<Key>>) -> Vec<Key> {
        let keys = self.keys.as_deref();
        keys.and_then(|keys| which(keys).ok()).unwrap_or_default()
    }
}

fn has(keys: &[Key], key: &Key) -> bool {
    keys.iter()
        .any(|known| known.fingerprint == key.fingerprint)
}

/// Whether `line`, as written in `.gpg-id`, is this key: a fingerprint or
/// the end of one, or its address.
pub(crate) fn names(line: &str, key: &Key) -> bool {
    let id = line.trim_start_matches("0x").to_uppercase();
    let is_id = id.len() >= 16 && id.chars().all(|c| c.is_ascii_hexdigit());
    (is_id && key.fingerprint.to_uppercase().ends_with(&id))
        || (!key.email().is_empty() && key.email().eq_ignore_ascii_case(line))
}
