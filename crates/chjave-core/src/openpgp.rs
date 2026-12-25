//! OpenPGP in this process, for a device that cannot run GnuPG: the iPhone.
//!
//! It reads and writes the same files as GnuPG, so a store moves between a
//! Mac and an iPhone untouched. Done with rPGP, a pure Rust implementation:
//! nothing in C to build for iOS. It reads the OCB packets GnuPG 2.3 and
//! later writes to keys that advertise AEAD, which GnuPG 2.4 and 2.5 do by
//! default; it writes what every GnuPG reads (SEIPD v1, no compression, as
//! `pass` asks GnuPG to).
//!
//! A [`Keyring`] holds the private keys of the person, as they were
//! imported (still protected by their passphrase), and the public keys of
//! the people they share folders with. [`Keyring::unlock`] removes the
//! passphrase from a copy kept in memory while the vault is open;
//! [`Keyring::lock`] drops that copy, which wipes it. Decrypting never asks
//! for the passphrase again: an iPhone unlocks once, with Face ID.

use std::collections::HashMap;
use std::io::Cursor;
use std::sync::RwLock;
use std::time::{SystemTime, UNIX_EPOCH};

use pgp::composed::{
    ArmorOptions, DecryptionOptions, Deserializable, Esk, Message, MessageBuilder, SignedPublicKey,
    SignedPublicSubKey, SignedSecretKey, TheRing,
};
use pgp::crypto::sym::SymmetricKeyAlgorithm;
use pgp::packet::{Signature, SignatureType};
use pgp::types::{
    EcdhPublicParams, EcdsaPublicParams, ExpirationDuration, KeyDetails, KeyId, Password,
    PublicParams, SecretParams,
};
use zeroize::Zeroizing;

use crate::crypto::Crypto;
use crate::error::{Error, Result};
use crate::gpg::Key;
use crate::keys::Keys;

/// The keys of this device: the person's own, and those of the people a
/// folder is shared with.
#[derive(Debug, Default)]
pub struct Keyring {
    inner: RwLock<Inner>,
}

#[derive(Debug, Default)]
struct Inner {
    /// The person's private keys, as imported: protected by a passphrase.
    secret: Vec<SignedSecretKey>,
    /// Copies of `secret` without their passphrase, while the keyring is
    /// unlocked. Their secret parts are wiped when dropped.
    unlocked: Vec<SignedSecretKey>,
    /// Public keys of other people.
    public: Vec<SignedPublicKey>,
}

impl Keyring {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds the private keys of `data`, an export of GnuPG (`gpg --armor
    /// --export-secret-keys`, text or binary). A key already here is
    /// replaced. Returns the keys added. They stay locked.
    pub fn import_secret_keys(&self, data: &[u8]) -> Result<Vec<Key>> {
        let keys = parse_secret_keys(data)?;
        let mut inner = self.write();
        let added = keys
            .iter()
            .map(|key| describe(&key.to_public_key()))
            .collect();
        for key in keys {
            let fingerprint = key.fingerprint();
            inner
                .secret
                .retain(|known| known.fingerprint() != fingerprint);
            inner
                .unlocked
                .retain(|known| known.fingerprint() != fingerprint);
            inner
                .public
                .retain(|known| known.fingerprint() != fingerprint);
            inner.secret.push(key);
        }
        Ok(added)
    }

    /// Adds the public keys of `data`. A key already here is replaced.
    /// Returns the keys added.
    pub fn import_public_keys(&self, data: &[u8]) -> Result<Vec<Key>> {
        let keys = parse_public_keys(data)?;
        let mut inner = self.write();
        let added = keys.iter().map(describe).collect();
        for key in keys {
            let fingerprint = key.fingerprint();
            if inner
                .secret
                .iter()
                .any(|own| own.fingerprint() == fingerprint)
            {
                continue;
            }
            inner
                .public
                .retain(|known| known.fingerprint() != fingerprint);
            inner.public.push(key);
        }
        Ok(added)
    }

    /// The person's own keys.
    pub fn secret_keys(&self) -> Vec<Key> {
        let inner = self.read();
        inner
            .secret
            .iter()
            .map(|key| describe(&key.to_public_key()))
            .collect()
    }

    /// The public keys of other people.
    pub fn public_keys(&self) -> Vec<Key> {
        self.read().public.iter().map(describe).collect()
    }

    /// True while the private keys cannot decrypt.
    pub fn is_locked(&self) -> bool {
        let inner = self.read();
        inner.unlocked.len() < inner.secret.len() || inner.secret.is_empty()
    }

    /// Opens the private keys with `passphrase`, for as long as the vault
    /// stays open. A key without a passphrase opens with "". Fails, and
    /// stays locked, if the passphrase opens none of them.
    pub fn unlock(&self, passphrase: &str) -> Result<()> {
        let password = Password::from(passphrase);
        let mut inner = self.write();
        if inner.secret.is_empty() {
            return Err(Error::KeyMissing { key: String::new() });
        }
        let mut unlocked = Vec::new();
        for key in &inner.secret {
            if let Some(open) = without_passphrase(key, &password) {
                unlocked.push(open);
            }
        }
        if unlocked.is_empty() {
            return Err(Error::KeyLocked {
                detail: "the passphrase is wrong".to_string(),
            });
        }
        inner.unlocked = unlocked;
        Ok(())
    }

    /// Forgets the opened keys. Their secret parts are wiped.
    pub fn lock(&self) {
        self.write().unlocked.clear();
    }

    /// Forgets every key, private and public.
    pub fn clear(&self) {
        let mut inner = self.write();
        inner.secret.clear();
        inner.unlocked.clear();
        inner.public.clear();
    }

    fn read(&self) -> std::sync::RwLockReadGuard<'_, Inner> {
        self.inner
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn write(&self) -> std::sync::RwLockWriteGuard<'_, Inner> {
        self.inner
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl Crypto for Keyring {
    fn decrypt(&self, ciphertext: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
        let message = Message::from_bytes(ciphertext).map_err(openpgp)?;
        let Message::Encrypted { esk, .. } = &message else {
            return Err(Error::OpenPgp {
                message: "the file is not encrypted".to_string(),
            });
        };
        // Who the file is for. GnuPG may hide a recipient (id 0): any key
        // may be the one.
        let recipients: Vec<KeyId> = esk
            .iter()
            .filter_map(|esk| match esk {
                Esk::PublicKeyEncryptedSessionKey(packet) => packet.id().ok().cloned(),
                Esk::SymKeyEncryptedSessionKey(_) => None,
            })
            .collect();
        let hidden = recipients
            .iter()
            .any(|id| id.as_ref().iter().all(|byte| *byte == 0));
        let for_key =
            |key: &SignedSecretKey| hidden || key_ids(key).iter().any(|id| recipients.contains(id));

        let inner = self.read();
        let candidates: Vec<&SignedSecretKey> =
            inner.unlocked.iter().filter(|key| for_key(key)).collect();
        if candidates.is_empty() {
            if inner.secret.iter().any(for_key) {
                return Err(Error::KeyLocked {
                    detail: "the key is locked".to_string(),
                });
            }
            let key = recipients
                .first()
                .map(|id| {
                    id.as_ref()
                        .iter()
                        .map(|byte| format!("{byte:02X}"))
                        .collect::<String>()
                })
                .unwrap_or_default();
            return Err(Error::KeyMissing { key });
        }

        let empty = Password::empty();
        let ring = TheRing {
            secret_keys: candidates.clone(),
            key_passwords: vec![&empty; candidates.len()],
            decrypt_options: DecryptionOptions::new().enable_gnupg_aead(),
            ..Default::default()
        };
        let (mut decrypted, _) = message.decrypt_the_ring(ring, true).map_err(openpgp)?;
        if decrypted.is_compressed() {
            decrypted = decrypted.decompress().map_err(openpgp)?;
        }
        Ok(Zeroizing::new(decrypted.as_data_vec().map_err(Error::Io)?))
    }

    fn encrypt(&self, plaintext: &[u8], recipients: &[String]) -> Result<Vec<u8>> {
        if recipients.is_empty() {
            return Err(Error::NoRecipients);
        }
        let inner = self.read();
        let known: Vec<SignedPublicKey> = inner
            .secret
            .iter()
            .map(SignedSecretKey::to_public_key)
            .chain(inner.public.iter().cloned())
            .collect();
        drop(inner);

        let now = unix_now();
        let mut targets: Vec<Target> = Vec::new();
        for recipient in recipients {
            let (wanted, exact) = match recipient.strip_suffix('!') {
                Some(wanted) => (wanted, true),
                None => (recipient.as_str(), false),
            };
            let certificate = known
                .iter()
                .find(|certificate| names(certificate, wanted))
                .ok_or_else(|| Error::PublicKeyMissing {
                    key: recipient.clone(),
                })?;
            let target = if exact {
                exact_subkey(certificate, wanted)
            } else {
                encryption_key(certificate, now)
            };
            targets.push(target.ok_or_else(|| Error::RecipientUnusable {
                key: recipient.clone(),
            })?);
        }

        let mut rng = rand::thread_rng();
        let mut builder = MessageBuilder::from_bytes("", plaintext.to_vec())
            .seipd_v1(&mut rng, SymmetricKeyAlgorithm::AES256);
        for target in &targets {
            match target {
                Target::Primary(key) => builder.encrypt_to_key(&mut rng, &key.primary_key),
                Target::Subkey(key) => builder.encrypt_to_key(&mut rng, &key.key),
            }
            .map_err(openpgp)?;
        }
        builder.to_vec(&mut rng).map_err(openpgp)
    }
}

impl Keyring {
    /// The certificate `wanted` names, the person's own first.
    fn find(&self, wanted: &str) -> Option<SignedPublicKey> {
        let inner = self.read();
        inner
            .secret
            .iter()
            .map(SignedSecretKey::to_public_key)
            .chain(inner.public.iter().cloned())
            .find(|certificate| names(certificate, wanted))
    }
}

/// Being in the keyring is being trusted: a key enters it once its
/// fingerprint was read aloud, and nothing else puts one there.
impl Keys for Keyring {
    fn public_keys(&self) -> Result<Vec<Key>> {
        let others = self.read().public.iter().map(describe).collect();
        Ok([Keyring::secret_keys(self), others].concat())
    }

    fn secret_keys(&self) -> Result<Vec<Key>> {
        Ok(Keyring::secret_keys(self))
    }

    fn public_key(&self, key: &str) -> Option<Key> {
        self.find(key).as_ref().map(describe)
    }

    fn has_secret_key(&self, key: &str) -> bool {
        self.read()
            .secret
            .iter()
            .any(|own| names(&own.to_public_key(), key))
    }

    fn public_key_text(&self, fingerprint: &str) -> Result<Vec<u8>> {
        let certificate = self.find(fingerprint).ok_or_else(|| Error::KeyMissing {
            key: fingerprint.to_string(),
        })?;
        certificate
            .to_armored_bytes(ArmorOptions::default())
            .map_err(openpgp)
    }

    fn read_keys(&self, data: &[u8]) -> Result<Vec<Key>> {
        read_keys(data)
    }

    fn trust(&self, data: &[u8], fingerprint: &str) -> Result<()> {
        // The one that was read aloud, not those that came along with it.
        let checked = parse_public_keys(data)?
            .into_iter()
            .find(|key| describe(key).fingerprint.eq_ignore_ascii_case(fingerprint))
            .ok_or(Error::NoKeyFound)?;
        let mut inner = self.write();
        let same = |known: &SignedPublicKey| known.fingerprint() == checked.fingerprint();
        if inner.secret.iter().any(|own| same(&own.to_public_key())) {
            return Ok(());
        }
        inner.public.retain(|known| !same(known));
        inner.public.push(checked);
        Ok(())
    }

    /// The keyring keeps no dates.
    fn certified(&self, _fingerprints: &[&str]) -> HashMap<String, u64> {
        HashMap::new()
    }
}

/// The keys in an export, read without adding them anywhere: what to show
/// before trusting one. Private keys are listed by their public half.
pub fn read_keys(data: &[u8]) -> Result<Vec<Key>> {
    if let Ok(keys) = parse_secret_keys(data) {
        return Ok(keys
            .iter()
            .map(|key| describe(&key.to_public_key()))
            .collect());
    }
    Ok(parse_public_keys(data)?.iter().map(describe).collect())
}

/// The key a file is encrypted with.
enum Target {
    Primary(SignedPublicKey),
    Subkey(SignedPublicSubKey),
}

fn parse_secret_keys(data: &[u8]) -> Result<Vec<SignedSecretKey>> {
    let keys: Vec<SignedSecretKey> = if is_armored(data) {
        SignedSecretKey::from_armor_many(Cursor::new(data))
            .map_err(openpgp)?
            .0
            .collect::<std::result::Result<_, _>>()
            .map_err(openpgp)?
    } else {
        SignedSecretKey::from_bytes_many(Cursor::new(data))
            .map_err(openpgp)?
            .collect::<std::result::Result<_, _>>()
            .map_err(openpgp)?
    };
    if keys.is_empty() {
        return Err(Error::NoKeyFound);
    }
    for key in &keys {
        key.verify_bindings().map_err(openpgp)?;
    }
    Ok(keys)
}

fn parse_public_keys(data: &[u8]) -> Result<Vec<SignedPublicKey>> {
    let keys: Vec<SignedPublicKey> = if is_armored(data) {
        SignedPublicKey::from_armor_many(Cursor::new(data))
            .map_err(|_| Error::NoKeyFound)?
            .0
            .collect::<std::result::Result<_, _>>()
            .map_err(openpgp)?
    } else {
        SignedPublicKey::from_bytes_many(Cursor::new(data))
            .map_err(|_| Error::NoKeyFound)?
            .collect::<std::result::Result<_, _>>()
            .map_err(openpgp)?
    };
    if keys.is_empty() {
        return Err(Error::NoKeyFound);
    }
    for key in &keys {
        key.verify_bindings().map_err(openpgp)?;
    }
    Ok(keys)
}

fn is_armored(data: &[u8]) -> bool {
    let start = data
        .iter()
        .position(|byte| !byte.is_ascii_whitespace())
        .unwrap_or(0);
    data[start..].starts_with(b"-----BEGIN PGP")
}

/// A copy of `key` whose decryption keys no longer need `password`. None
/// if the password opens none of them. Keys that cannot decrypt (a primary
/// key that only signs, or one GnuPG kept offline) are left as they are.
fn without_passphrase(key: &SignedSecretKey, password: &Password) -> Option<SignedSecretKey> {
    let mut open = key.clone();
    let mut opened_any = false;
    let mut failed = false;
    if open.primary_key.algorithm().can_encrypt() {
        match &open.primary_key.secret_params() {
            SecretParams::Plain(_) => opened_any = true,
            SecretParams::Encrypted(_) => match open.primary_key.remove_password(password) {
                Ok(()) => opened_any = true,
                Err(_) => failed = true,
            },
        }
    }
    for subkey in &mut open.secret_subkeys {
        if !subkey.key.algorithm().can_encrypt() {
            continue;
        }
        match subkey.key.secret_params() {
            SecretParams::Plain(_) => opened_any = true,
            SecretParams::Encrypted(_) => match subkey.key.remove_password(password) {
                Ok(()) => opened_any = true,
                Err(_) => failed = true,
            },
        }
    }
    (opened_any && !failed).then_some(open)
}

/// The key ids a file can be addressed to, for this key: the primary key
/// and every subkey.
fn key_ids(key: &SignedSecretKey) -> Vec<KeyId> {
    std::iter::once(key.primary_key.legacy_key_id())
        .chain(
            key.secret_subkeys
                .iter()
                .map(|subkey| subkey.key.legacy_key_id()),
        )
        .chain(
            key.public_subkeys
                .iter()
                .map(|subkey| subkey.key.legacy_key_id()),
        )
        .collect()
}

/// Whether `wanted`, as a `.gpg-id` line or a GnuPG argument, names this
/// certificate: a fingerprint or key id of the key or of a subkey (with or
/// without "0x"), an email address, or a part of a user id.
fn names(certificate: &SignedPublicKey, wanted: &str) -> bool {
    let wanted = wanted.trim();
    let hex = wanted
        .strip_prefix("0x")
        .or_else(|| wanted.strip_prefix("0X"))
        .unwrap_or(wanted);
    if matches!(hex.len(), 8 | 16 | 40 | 64) && hex.chars().all(|c| c.is_ascii_hexdigit()) {
        let hex = hex.to_ascii_uppercase();
        return fingerprints(certificate)
            .iter()
            .any(|fingerprint| fingerprint.ends_with(&hex));
    }
    let user_ids = user_ids(certificate);
    if let Some(email) = wanted
        .strip_prefix('<')
        .and_then(|rest| rest.strip_suffix('>'))
        .or_else(|| wanted.contains('@').then_some(wanted))
        .filter(|email| !email.contains(' '))
    {
        return user_ids.iter().any(|user_id| {
            email_of(user_id).is_some_and(|known| known.eq_ignore_ascii_case(email))
        });
    }
    let wanted = wanted.to_lowercase();
    user_ids
        .iter()
        .any(|user_id| user_id.to_lowercase().contains(&wanted))
}

/// The fingerprints of the key and of its subkeys, in capitals.
fn fingerprints(certificate: &SignedPublicKey) -> Vec<String> {
    std::iter::once(format!("{:X}", certificate.primary_key.fingerprint()))
        .chain(
            certificate
                .public_subkeys
                .iter()
                .map(|subkey| format!("{:X}", subkey.key.fingerprint())),
        )
        .collect()
}

fn user_ids(certificate: &SignedPublicKey) -> Vec<String> {
    certificate
        .details
        .users
        .iter()
        .map(|user| String::from_utf8_lossy(user.id.id()).into_owned())
        .collect()
}

fn email_of(user_id: &str) -> Option<&str> {
    match user_id.split_once('<') {
        Some((_, rest)) => rest.split_once('>').map(|(email, _)| email.trim()),
        None => user_id.contains('@').then_some(user_id.trim()),
    }
}

/// The subkey `wanted` names, used as it is ("KEYID!" in GnuPG terms).
fn exact_subkey(certificate: &SignedPublicKey, wanted: &str) -> Option<Target> {
    let hex = wanted.trim_start_matches("0x").to_ascii_uppercase();
    if format!("{:X}", certificate.primary_key.fingerprint()).ends_with(&hex) {
        return certificate
            .primary_key
            .algorithm()
            .can_encrypt()
            .then(|| Target::Primary(certificate.clone()));
    }
    certificate
        .public_subkeys
        .iter()
        .find(|subkey| format!("{:X}", subkey.key.fingerprint()).ends_with(&hex))
        .filter(|subkey| subkey.key.algorithm().can_encrypt())
        .map(|subkey| Target::Subkey(subkey.clone()))
}

/// The key GnuPG would encrypt to: the newest subkey that may encrypt, is
/// bound to the key, and is neither revoked nor expired. The primary key
/// itself when it is the only one (old RSA keys). None when the key is
/// revoked or expired, or has nothing to encrypt with.
fn encryption_key(certificate: &SignedPublicKey, now: u64) -> Option<Target> {
    let primary_created = u64::from(certificate.primary_key.created_at().as_secs());
    let revoked = !certificate.details.revocation_signatures.is_empty();
    let primary_expires = primary_expiry(certificate, primary_created);
    if revoked || primary_expires.is_some_and(|expires| expires <= now) {
        return None;
    }
    let usable = certificate
        .public_subkeys
        .iter()
        .filter_map(|subkey| {
            let binding = newest(&subkey.signatures, SignatureType::SubkeyBinding)?;
            let flags = binding.key_flags();
            let may_encrypt = flags.encrypt_comms() || flags.encrypt_storage();
            let created = u64::from(subkey.key.created_at().as_secs());
            let expired = expiry(binding, created).is_some_and(|expires| expires <= now);
            let is_revoked = subkey
                .signatures
                .iter()
                .any(|signature| signature.typ() == Some(SignatureType::SubkeyRevocation));
            (may_encrypt && !expired && !is_revoked && subkey.key.algorithm().can_encrypt())
                .then_some((created, subkey))
        })
        .max_by_key(|(created, _)| *created)
        .map(|(_, subkey)| Target::Subkey(subkey.clone()));
    usable.or_else(|| {
        certificate
            .primary_key
            .algorithm()
            .can_encrypt()
            .then(|| Target::Primary(certificate.clone()))
    })
}

/// The newest signature of `kind` among `signatures`.
fn newest(signatures: &[Signature], kind: SignatureType) -> Option<&Signature> {
    signatures
        .iter()
        .filter(|signature| signature.typ() == Some(kind))
        .max_by_key(|signature| signature.created().map(|created| created.as_secs()))
}

/// When a key made at `created` stops, by the signature that binds it.
fn expiry(signature: &Signature, created: u64) -> Option<u64> {
    match signature.key_expiration_time()? {
        ExpirationDuration::NoExpiration => None,
        ExpirationDuration::Expiring { duration } => Some(created + u64::from(duration.get())),
    }
}

/// When the primary key stops: its newest self-signature says so.
fn primary_expiry(certificate: &SignedPublicKey, created: u64) -> Option<u64> {
    let own = certificate.primary_key.legacy_key_id();
    certificate
        .details
        .users
        .iter()
        .flat_map(|user| user.signatures.iter())
        .chain(certificate.details.direct_signatures.iter())
        .filter(|signature| {
            signature
                .issuer_key_id()
                .iter()
                .any(|issuer| **issuer == own)
        })
        .max_by_key(|signature| signature.created().map(|created| created.as_secs()))
        .and_then(|signature| expiry(signature, created))
}

/// What a person reads about a key.
fn describe(certificate: &SignedPublicKey) -> Key {
    let created = u64::from(certificate.primary_key.created_at().as_secs());
    Key {
        fingerprint: format!("{:X}", certificate.primary_key.fingerprint()),
        user_id: user_ids(certificate).into_iter().next().unwrap_or_default(),
        created: Some(created),
        expires: primary_expiry(certificate, created),
        algorithm: algorithm(certificate.primary_key.public_params()),
    }
}

/// "ed25519", "rsa4096", "nistp256": the names GnuPG lists.
fn algorithm(params: &PublicParams) -> String {
    match params {
        PublicParams::EdDSALegacy(_) | PublicParams::Ed25519(_) => "ed25519".into(),
        PublicParams::Ed448(_) => "ed448".into(),
        PublicParams::X25519(_) => "cv25519".into(),
        PublicParams::X448(_) => "cv448".into(),
        PublicParams::RSA(rsa) => format!("rsa{}", rsa::traits::PublicKeyParts::size(&rsa.key) * 8),
        PublicParams::ECDH(EcdhPublicParams::Curve25519Legacy { .. }) => "cv25519".into(),
        PublicParams::ECDH(EcdhPublicParams::P256 { .. })
        | PublicParams::ECDSA(EcdsaPublicParams::P256 { .. }) => "nistp256".into(),
        PublicParams::ECDH(EcdhPublicParams::P384 { .. })
        | PublicParams::ECDSA(EcdsaPublicParams::P384 { .. }) => "nistp384".into(),
        PublicParams::ECDH(EcdhPublicParams::P521 { .. })
        | PublicParams::ECDSA(EcdsaPublicParams::P521 { .. }) => "nistp521".into(),
        _ => String::new(),
    }
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

fn openpgp(error: pgp::errors::Error) -> Error {
    Error::OpenPgp {
        message: error.to_string(),
    }
}
