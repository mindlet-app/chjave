//! The SSH key a device reaches the remote of the store with.
//!
//! The iPhone makes its own: an Ed25519 key pair whose private half never
//! leaves it (the app keeps it in the keychain). The person adds the public
//! half to the remote, as a deploy key of the repository: it opens that
//! repository and nothing else.

use ssh_key::private::{Ed25519Keypair, KeypairData};
use ssh_key::{LineEnding, PrivateKey};
use zeroize::Zeroizing;

use crate::error::{Error, Result};

/// A key pair in the OpenSSH formats.
pub struct KeyPair {
    /// "-----BEGIN OPENSSH PRIVATE KEY-----…", without a passphrase: the
    /// keychain protects it.
    pub private: Zeroizing<String>,
    /// "ssh-ed25519 AAAA… comment": what to paste on GitHub or GitLab.
    pub public: String,
    /// "SHA256:…", as `ssh-keygen -l` and GitHub show it.
    pub fingerprint: String,
}

/// Makes a new Ed25519 key pair. `comment` ends the public line: it says
/// whose and which device the key is, to whoever reads the list of keys.
pub fn generate(comment: &str) -> Result<KeyPair> {
    let mut seed = Zeroizing::new([0u8; 32]);
    getrandom::fill(seed.as_mut()).map_err(|error| Error::Io(std::io::Error::other(error)))?;
    let keypair = Ed25519Keypair::from_seed(&seed);
    let private = PrivateKey::new(KeypairData::Ed25519(keypair), comment).map_err(ssh)?;
    let public = private.public_key();
    Ok(KeyPair {
        private: private.to_openssh(LineEnding::LF).map_err(ssh)?,
        public: public.to_openssh().map_err(ssh)?,
        fingerprint: public.fingerprint(Default::default()).to_string(),
    })
}

/// The public line and fingerprint of a private key in the OpenSSH format.
pub fn public_of(private: &str) -> Result<(String, String)> {
    let key = PrivateKey::from_openssh(private).map_err(ssh)?;
    let public = key.public_key();
    Ok((
        public.to_openssh().map_err(ssh)?,
        public.fingerprint(Default::default()).to_string(),
    ))
}

fn ssh(error: ssh_key::Error) -> Error {
    Error::Git {
        message: format!("SSH key: {error}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_a_key_github_accepts() {
        let pair = generate("chjave iPhone").unwrap();
        assert!(
            pair.private
                .starts_with("-----BEGIN OPENSSH PRIVATE KEY-----")
        );
        assert!(pair.public.starts_with("ssh-ed25519 AAAA"));
        assert!(pair.public.ends_with(" chjave iPhone"));
        assert!(pair.fingerprint.starts_with("SHA256:"));
        let (public, fingerprint) = public_of(&pair.private).unwrap();
        assert_eq!(public, pair.public);
        assert_eq!(fingerprint, pair.fingerprint);
        // Two keys are never the same.
        assert_ne!(generate("x").unwrap().public, generate("x").unwrap().public);
    }
}
