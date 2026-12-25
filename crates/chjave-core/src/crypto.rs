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

/// Encryption for the tests of what happens when a change stops halfway.
#[cfg(test)]
pub(crate) mod rehearsal {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;
    use crate::backend::{Backend, GitEngine};
    use crate::error::Error;

    /// Hides nothing: "for ME ADA: " and the content. Refuses one of the
    /// encryptions, just after `on_stop`.
    struct Rehearsal {
        /// How many encryptions are left before the one it refuses.
        left: AtomicUsize,
        on_stop: Box<dyn Fn() + Send + Sync>,
    }

    impl fmt::Debug for Rehearsal {
        fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("Rehearsal")
        }
    }

    impl Crypto for Rehearsal {
        fn decrypt(&self, ciphertext: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
            let text = String::from_utf8_lossy(ciphertext);
            let (_, content) = text.split_once(": ").ok_or(Error::NoKeyFound)?;
            Ok(Zeroizing::new(content.as_bytes().to_vec()))
        }

        fn encrypt(&self, plaintext: &[u8], recipients: &[String]) -> Result<Vec<u8>> {
            if self.left.fetch_sub(1, Ordering::Relaxed) == 0 {
                (self.on_stop)();
                return Err(Error::NoKeyFound);
            }
            let content = String::from_utf8_lossy(plaintext);
            Ok(format!("for {}: {content}", recipients.join(" ")).into_bytes())
        }
    }

    /// A backend that encrypts `count` times, then calls `on_stop` and
    /// refuses.
    pub(crate) fn stopping_after(
        count: usize,
        on_stop: impl Fn() + Send + Sync + 'static,
    ) -> Backend {
        Backend {
            crypto: Arc::new(Rehearsal {
                left: AtomicUsize::new(count),
                on_stop: Box::new(on_stop),
            }),
            git: GitEngine::Program,
        }
    }
}
