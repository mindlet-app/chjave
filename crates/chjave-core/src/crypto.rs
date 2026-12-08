//! Who encrypts and decrypts the entries.
//!
//! A store does not care how: it hands bytes to a [`Crypto`] and gets bytes
//! back. On the Mac and in the command line that is GnuPG, the program
//! `pass` itself uses ([`GnuPg`]). On the iPhone, which starts no other
//! program, it is OpenPGP done in this process (`openpgp::Keyring`, with
//! the `native` feature). Both read and write the same files.

use std::fmt;

use zeroize::Zeroizing;

use crate::error::Result;
use crate::gpg::Gpg;

pub trait Crypto: Send + Sync + fmt::Debug {
    /// The content of an encrypted entry. Wiped from memory when dropped.
    fn decrypt(&self, ciphertext: &[u8]) -> Result<Zeroizing<Vec<u8>>>;

    /// `plaintext` encrypted for every key of `recipients`, as `.gpg-id`
    /// names them: fingerprints, key ids or email addresses.
    fn encrypt(&self, plaintext: &[u8], recipients: &[String]) -> Result<Vec<u8>>;
}

/// The `gpg` program, looked for each time it is needed: installing GnuPG
/// while Chjave runs is enough, and a missing GnuPG is said when it matters.
#[derive(Debug, Default, Clone, Copy)]
pub struct GnuPg;

impl Crypto for GnuPg {
    fn decrypt(&self, ciphertext: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
        Gpg::find()?.decrypt_data(ciphertext)
    }

    fn encrypt(&self, plaintext: &[u8], recipients: &[String]) -> Result<Vec<u8>> {
        Gpg::find()?.encrypt_data(plaintext, recipients)
    }
}
