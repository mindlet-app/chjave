//! Who holds the keys of people, as sharing a folder needs it.
//!
//! On the Mac and in the command line that is GnuPG, with its keyring and
//! its signatures. On the iPhone, which has no GnuPG, it is the
//! `openpgp::Keyring` of this process (feature `native`). [`crate::share`]
//! asks both the same questions.

use crate::error::Result;
use crate::gpg::{Gpg, Key};

pub trait Keys {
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

    /// When the key was checked with its owner, Unix time, if that is
    /// written somewhere.
    fn certified(&self, key: &str) -> Option<u64>;
}

impl Keys for Gpg {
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
        if Gpg::certified(self, fingerprint).is_none() && !Gpg::has_secret_key(self, fingerprint) {
            self.certify(fingerprint)?;
        }
        Ok(())
    }

    fn certified(&self, key: &str) -> Option<u64> {
        Gpg::certified(self, key)
    }
}
