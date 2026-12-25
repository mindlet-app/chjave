//! The bridge between `chjave-core` and Swift.
//!
//! Thin on purpose. This crate only translates: Rust types that Swift cannot
//! read (`Path`, `Result`, borrowed data) become types it can. UniFFI reads
//! the attributes below and writes the Swift side.
//!
//! Every function here blocks until it is done: Swift calls them off the
//! main thread.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use chjave_core::backend::Backend;
use chjave_core::clock::now;
use chjave_core::crypto::Crypto;
use chjave_core::generate::{self, Recipe};
use chjave_core::git;
use chjave_core::gpg::{self, Gpg};
use chjave_core::keys::Keys;
use chjave_core::openpgp;
use chjave_core::otp::Totp;
use chjave_core::secret::Secret;
use chjave_core::store::{self, Store};
use chjave_core::usage::{self, Usage};
use chjave_core::{audit, change, dev, health, import, overview, search, share, space};
use zeroize::Zeroizing;

mod files;
mod sites;
mod spaces;

uniffi::setup_scaffolding!();

// ------------------------------------------------------------------ errors

/// What can go wrong, by name. The app translates each case for people;
/// the texts below are for logs.
#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum VaultError {
    #[error("there is no password store at {path}")]
    StoreMissing { path: String },
    #[error("the password store at {path} cannot be read: {reason}")]
    StoreUnreadable { path: String, reason: String },
    #[error("no entry is named {path}")]
    EntryNotFound { path: String },
    #[error("an entry named {path} already exists")]
    EntryExists { path: String },
    #[error("{path} is not a valid entry name")]
    InvalidName { path: String },
    #[error("GnuPG is not installed")]
    GpgMissing,
    #[error("the private key {key} is not on this machine")]
    KeyMissing { key: String },
    #[error("the private key is locked: {detail}")]
    KeyLocked { detail: String },
    #[error("the store does not say who to encrypt for")]
    NoRecipients,
    #[error("the public key {key} cannot be used to encrypt")]
    RecipientUnusable { key: String },
    #[error("GnuPG failed: {message}")]
    Gpg { message: String },
    #[error("no public key was found")]
    NoKeyFound,
    #[error("no key of yours would be left to open this folder")]
    LastOwnKey,
    #[error("this entry has no two-factor code")]
    NoOtp,
    #[error("the two-factor setup is not valid: {reason}")]
    InvalidOtp { reason: String },
    #[error("Git is not installed")]
    GitMissing,
    #[error("the store is not a Git repository")]
    NotARepository,
    #[error("the store has no remote to sync with")]
    NoRemote,
    #[error("the remote cannot be reached")]
    Offline,
    #[error("the same entry changed on both sides")]
    Conflict,
    #[error("Git failed: {message}")]
    Git { message: String },
    #[error("the public key {key} is not on this device")]
    PublicKeyMissing { key: String },
    #[error("OpenPGP: {message}")]
    OpenPgp { message: String },
    #[error("the remote refused this device: {detail}")]
    AccessDenied { detail: String },
    #[error("the identity of {host} is not the one known")]
    HostKeyChanged { host: String },
    #[error("{path} overlaps a folder with its own repository")]
    SpaceOverlap { path: String },
    #[error("this repository is not a password store")]
    NotAStore,
    #[error("the remote repository is not empty")]
    RemoteNotEmpty,
    #[error("some changes were not sent yet")]
    Unsent,
    #[error("GitHub refused: {message}")]
    GitHub { message: String },
    #[error("no file is named {name}")]
    FileNotFound { name: String },
    #[error("a file named {name} is already there")]
    FileExists { name: String },
    #[error("{name} is not a valid file name")]
    InvalidFileName { name: String },
    #[error("the file is too big: {size} bytes")]
    FileTooBig { size: u64 },
    #[error("{message}")]
    Io { message: String },
}

impl From<chjave_core::Error> for VaultError {
    fn from(error: chjave_core::Error) -> Self {
        use chjave_core::Error as Core;
        let text = |path: PathBuf| path.display().to_string();
        match error {
            Core::StoreMissing { path } => Self::StoreMissing { path: text(path) },
            Core::StoreUnreadable { path, source } => Self::StoreUnreadable {
                path: text(path),
                reason: source.to_string(),
            },
            Core::EntryNotFound { path } => Self::EntryNotFound { path },
            Core::EntryExists { path } => Self::EntryExists { path },
            Core::InvalidName { path } => Self::InvalidName { path },
            Core::GpgMissing => Self::GpgMissing,
            Core::KeyMissing { key } => Self::KeyMissing { key },
            Core::KeyLocked { detail } => Self::KeyLocked { detail },
            Core::NoRecipients => Self::NoRecipients,
            Core::RecipientUnusable { key } => Self::RecipientUnusable { key },
            Core::Gpg { message } => Self::Gpg { message },
            Core::NoKeyFound => Self::NoKeyFound,
            Core::LastOwnKey => Self::LastOwnKey,
            Core::NoOtp => Self::NoOtp,
            Core::InvalidOtp { reason } => Self::InvalidOtp { reason },
            Core::GitMissing => Self::GitMissing,
            Core::NotARepository => Self::NotARepository,
            Core::NoRemote => Self::NoRemote,
            Core::Offline => Self::Offline,
            Core::Conflict => Self::Conflict,
            Core::Git { message } => Self::Git { message },
            Core::PublicKeyMissing { key } => Self::PublicKeyMissing { key },
            Core::OpenPgp { message } => Self::OpenPgp { message },
            Core::AccessDenied { detail } => Self::AccessDenied { detail },
            Core::HostKeyChanged { host } => Self::HostKeyChanged { host },
            Core::SpaceOverlap { path } => Self::SpaceOverlap { path },
            Core::NotAStore => Self::NotAStore,
            Core::RemoteNotEmpty => Self::RemoteNotEmpty,
            Core::Unsent => Self::Unsent,
            Core::GitHub { message } => Self::GitHub { message },
            Core::AttachmentNotFound { name } => Self::FileNotFound { name },
            Core::AttachmentExists { name } => Self::FileExists { name },
            Core::InvalidAttachmentName { name } => Self::InvalidFileName { name },
            Core::AttachmentTooBig { size } => Self::FileTooBig { size },
            Core::Io(error) => Self::Io {
                message: error.to_string(),
            },
        }
    }
}

type Result<T> = std::result::Result<T, VaultError>;

// ------------------------------------------------------------------ records

/// One entry of the store, such as "mindlet/github".
#[derive(Clone, uniffi::Record)]
pub struct Entry {
    /// Full path inside the store: "mindlet/github".
    pub path: String,
    /// Folder part: "mindlet". Empty for an entry at the root.
    pub folder: String,
    /// Last part: "github".
    pub name: String,
    /// Whether the entry has a two-factor code. Unknown (nil) until the
    /// entry was decrypted once on this machine.
    pub has_otp: Option<bool>,
    /// Unix time of the last use on this machine, if any.
    pub last_used: Option<u64>,
    /// The variable of a secret for developers, as last decrypted here.
    pub env: Option<String>,
    /// Its expiry, as written: "2027-03-01".
    pub expires: Option<String>,
    /// The website it opens: "https://github.com", and nothing after it.
    /// Empty when the entry has none, unknown (nil) until it was decrypted
    /// once on this machine.
    pub site: Option<String>,
    /// Pinned by the person, on this machine only.
    pub is_favorite: bool,
}

impl Entry {
    fn annotated(entry: store::Entry, usage: &Usage) -> Self {
        let record = usage.record(&entry.path);
        Self {
            site: record
                .and_then(|record| record.site.clone())
                .filter(|site| !site.is_empty())
                .or_else(|| overview::site_in_name(&entry.name))
                .or_else(|| record.and_then(|record| record.site.clone())),
            is_favorite: record.is_some_and(|record| record.favorite),
            has_otp: record.and_then(|record| record.has_otp),
            env: record.and_then(|record| record.env.clone()),
            expires: record.and_then(|record| record.expires.clone()),
            last_used: record
                .map(|record| record.last_used)
                .filter(|last_used| *last_used > 0),
            path: entry.path,
            folder: entry.folder,
            name: entry.name,
        }
    }

    fn to_core(&self) -> store::Entry {
        store::Entry {
            path: self.path.clone(),
            folder: self.folder.clone(),
            name: self.name.clone(),
        }
    }
}

/// An entry that matches a search.
#[derive(uniffi::Record)]
pub struct SearchHit {
    pub entry: Entry,
    /// Which characters of `entry.name` were found, counted in Unicode
    /// scalars from the start of the name. This is what a list highlights.
    pub name_positions: Vec<u32>,
    /// The same for `entry.folder`: why this entry and not its namesake.
    pub folder_positions: Vec<u32>,
}

/// What a folder holds, without decrypting anything. Each entry is there once.
#[derive(uniffi::Record)]
pub struct FolderOverview {
    /// The secrets for developers, the one that expires first on top.
    pub keys: Vec<Entry>,
    /// The other entries, by subfolder. What sits right in the folder first.
    pub places: Vec<Place>,
    /// The last change of anything in the folder. nil without a history.
    pub last_change: Option<Commit>,
}

/// A folder right inside the one looked at.
#[derive(uniffi::Record)]
pub struct Place {
    /// "prod". Empty for what sits right in the folder.
    pub name: String,
    /// Its path in the store: "clients/indigo/prod".
    pub folder: String,
    pub accounts: Vec<Entry>,
    /// How many secrets for developers are in there.
    pub keys: u32,
}

/// The decrypted content of an entry.
#[derive(Clone, uniffi::Record)]
pub struct SecretData {
    pub password: String,
    pub username: Option<String>,
    pub url: Option<String>,
    /// The `otpauth://` address that two-factor codes are computed from.
    pub otp_uri: Option<String>,
    /// The variable programs read it from: "STRIPE_SECRET_KEY". Set for a
    /// secret for developers.
    pub env: Option<String>,
    /// The day it stops working: "2027-03-01".
    pub expires: Option<String>,
    pub notes: String,
}

impl From<&Secret> for SecretData {
    fn from(secret: &Secret) -> Self {
        Self {
            password: secret.password.clone(),
            username: secret.username.clone(),
            url: secret.url.clone(),
            otp_uri: secret.otp_uri.clone(),
            env: secret.env.clone(),
            expires: secret.expires.clone(),
            notes: secret.notes.clone(),
        }
    }
}

impl From<SecretData> for Secret {
    fn from(data: SecretData) -> Self {
        let mut secret = Secret::default();
        secret.password = data.password;
        secret.username = data.username;
        secret.url = data.url;
        secret.otp_uri = data.otp_uri;
        secret.env = data.env;
        secret.expires = data.expires;
        secret.notes = data.notes;
        secret
    }
}

/// A two-factor code, and how long it stays valid.
#[derive(uniffi::Record)]
pub struct OtpCode {
    pub code: String,
    /// Seconds before the code changes.
    pub remaining: u64,
    /// How long each code lives, usually 30 seconds.
    pub period: u64,
    /// The site, as it names itself, when the setup says so.
    pub issuer: Option<String>,
    pub account: Option<String>,
}

/// What kind of password to make.
#[derive(uniffi::Enum)]
pub enum PasswordRecipe {
    Random {
        length: u32,
        digits: bool,
        symbols: bool,
        avoid_lookalikes: bool,
    },
    Pin {
        length: u32,
    },
}

#[derive(uniffi::Enum)]
pub enum Strength {
    Weak,
    Fair,
    Strong,
    VeryStrong,
}

impl From<generate::Strength> for Strength {
    fn from(strength: generate::Strength) -> Self {
        match strength {
            generate::Strength::Weak => Self::Weak,
            generate::Strength::Fair => Self::Fair,
            generate::Strength::Strong => Self::Strong,
            generate::Strength::VeryStrong => Self::VeryStrong,
        }
    }
}

#[derive(uniffi::Record)]
pub struct GeneratedPassword {
    pub password: String,
    pub entropy_bits: f64,
    pub strength: Strength,
}

#[derive(uniffi::Record)]
pub struct PasswordStrength {
    pub entropy_bits: f64,
    pub strength: Strength,
}

/// Where the store stands against its remote.
#[derive(uniffi::Record)]
pub struct SyncStatus {
    pub is_repository: bool,
    /// "origin/main", when the branch follows a remote one.
    pub upstream: Option<String>,
    pub remote_url: Option<String>,
    pub branch: Option<String>,
    /// Changes made here that the remote does not have yet.
    pub ahead: u32,
    /// Changes the remote has that are not here yet, as of the last sync.
    pub behind: u32,
    /// Files changed in the store but not committed.
    pub uncommitted: u32,
    /// Unix time of the last exchange with the remote.
    pub last_sync: Option<u64>,
}

impl From<git::SyncStatus> for SyncStatus {
    fn from(status: git::SyncStatus) -> Self {
        Self {
            is_repository: status.is_repository,
            upstream: status.upstream,
            remote_url: status.remote_url,
            branch: status.branch,
            ahead: status.ahead,
            behind: status.behind,
            uncommitted: status.uncommitted,
            last_sync: status.last_sync,
        }
    }
}

/// One change in the history of the store, or of one of its spaces.
#[derive(uniffi::Record)]
pub struct Commit {
    /// The folder whose repository holds it, "" for the store itself. The
    /// names in `message` start there: `describe_change` puts them back.
    pub space: String,
    pub id: String,
    pub author: String,
    /// Unix time.
    pub date: u64,
    pub message: String,
}

impl Commit {
    fn of(space: &str, commit: git::Commit) -> Self {
        Self {
            space: space.to_string(),
            id: commit.id,
            author: commit.author,
            date: commit.date,
            message: commit.message,
        }
    }
}

impl From<space::Event> for Commit {
    fn from(event: space::Event) -> Self {
        Self::of(&event.space, event.commit)
    }
}

/// One state of an entry, as the history keeps it.
#[derive(uniffi::Record)]
pub struct Version {
    pub commit: Commit,
    /// The name the entry had then.
    pub path: String,
}

impl From<store::Version> for Version {
    fn from(version: store::Version) -> Self {
        Self {
            commit: Commit::of(&version.space, version.commit),
            path: version.path,
        }
    }
}

impl From<&Version> for store::Version {
    fn from(version: &Version) -> Self {
        Self {
            commit: git::Commit {
                id: version.commit.id.clone(),
                author: version.commit.author.clone(),
                date: version.commit.date,
                message: version.commit.message.clone(),
            },
            path: version.path.clone(),
            space: version.commit.space.clone(),
        }
    }
}

/// An entry this Mac and the remote both changed. Each side is read as a
/// version: `Vault::read_version` decrypts it.
#[derive(uniffi::Record)]
pub struct Conflict {
    pub path: String,
    /// This Mac's side. None when it deleted the entry.
    pub mine: Option<Version>,
    /// The remote's side. None when it deleted the entry.
    pub theirs: Option<Version>,
    /// The entry where both sides last agreed: a field only one side
    /// changed takes that side. None when the entry did not exist.
    pub base: Option<Version>,
}

/// What stays of a conflicting entry. None for `secret` removes it.
#[derive(uniffi::Record)]
pub struct Settlement {
    pub path: String,
    pub secret: Option<SecretData>,
}

/// What a sync did.
#[derive(uniffi::Record)]
pub struct SyncReport {
    pub received: Vec<Commit>,
    pub sent: Vec<Commit>,
}

/// The health of the entries. See `chjave_core::audit`: entries and
/// reasons, never a value.
#[derive(uniffi::Record)]
pub struct Audit {
    pub checked: u32,
    pub unreadable: Vec<String>,
    /// Groups of entries sharing one password, the largest first.
    pub reused: Vec<Vec<String>>,
    pub weak: Vec<WeakPassword>,
    pub without_otp: Vec<String>,
    /// Unchanged for more than two years, the oldest first.
    pub old: Vec<OldPassword>,
    pub keys: Vec<KeyCheck>,
    /// Passwords to change since someone was taken off their folder.
    pub to_change: Vec<PasswordToChange>,
    /// Files whose entry is gone.
    pub orphans: Vec<String>,
}

#[derive(uniffi::Record)]
pub struct PasswordToChange {
    pub path: String,
    /// Who was taken off.
    pub person: String,
    /// Unix time.
    pub since: u64,
}

/// Someone a folder is encrypted for. See `chjave_core::share`.
#[derive(uniffi::Record)]
pub struct Person {
    /// As written in `.gpg-id`.
    pub recipient: String,
    /// The name to show: the key's, else `recipient`.
    pub name: String,
    /// None when GnuPG does not know the key.
    pub key: Option<KeyInfo>,
    /// When you checked its fingerprint with its owner, on this Mac.
    pub certified: Option<u64>,
    /// The private half is here.
    pub is_mine: bool,
}

/// Who can decrypt a folder.
#[derive(uniffi::Record)]
pub struct FolderSharing {
    pub folder: String,
    /// The folder whose `.gpg-id` decides; "" is the root of the store.
    pub decided_by: String,
    pub people: Vec<Person>,
}

/// A folder with its own `.gpg-id`, and how many keys it lists.
#[derive(uniffi::Record)]
pub struct SharedFolder {
    /// "" is the root of the store.
    pub folder: String,
    pub keys: u32,
}

#[derive(uniffi::Record)]
pub struct WeakPassword {
    pub path: String,
    pub weakness: Weakness,
}

#[derive(uniffi::Enum)]
pub enum Weakness {
    Common,
    Short { length: u32 },
    Simple,
}

#[derive(uniffi::Record)]
pub struct OldPassword {
    pub path: String,
    /// Unix time of the last change of the password.
    pub since: u64,
}

/// A key the store is encrypted for.
#[derive(uniffi::Record)]
pub struct KeyCheck {
    pub recipient: String,
    /// None when GnuPG does not know the key.
    pub key: Option<KeyInfo>,
    /// "" is the root of the store.
    pub folders: Vec<String>,
}

impl From<audit::Audit> for Audit {
    fn from(report: audit::Audit) -> Self {
        Self {
            checked: report.checked as u32,
            unreadable: report.unreadable,
            reused: report.reused,
            weak: report
                .weak
                .into_iter()
                .map(|weak| WeakPassword {
                    path: weak.path,
                    weakness: match weak.weakness {
                        audit::Weakness::Common => Weakness::Common,
                        audit::Weakness::Short(length) => Weakness::Short { length },
                        audit::Weakness::Simple => Weakness::Simple,
                    },
                })
                .collect(),
            without_otp: report.without_otp,
            old: report
                .old
                .into_iter()
                .map(|aged| OldPassword {
                    path: aged.path,
                    since: aged.since,
                })
                .collect(),
            keys: report
                .keys
                .into_iter()
                .map(|check| KeyCheck {
                    recipient: check.recipient,
                    key: check.key.map(KeyInfo::from),
                    folders: check.folders,
                })
                .collect(),
            to_change: report
                .to_change
                .into_iter()
                .map(|item| PasswordToChange {
                    path: item.path,
                    person: item.person,
                    since: item.since,
                })
                .collect(),
            orphans: report.orphans,
        }
    }
}

/// What an export from another password manager holds. See
/// `chjave_core::import`.
#[derive(uniffi::Record)]
pub struct ImportPreview {
    pub format: ImportFormat,
    /// The columns understood: header, then what it becomes.
    pub columns: Vec<ImportColumn>,
    pub rows: Vec<ImportRow>,
}

#[derive(uniffi::Enum)]
pub enum ImportFormat {
    Apple,
    Bitwarden,
    OnePassword,
    Chrome,
    Firefox,
    Other,
    Unknown,
}

#[derive(uniffi::Enum)]
pub enum ImportField {
    Title,
    Url,
    Username,
    Password,
    Notes,
    Otp,
    Folder,
    Kind,
}

#[derive(uniffi::Record)]
pub struct ImportColumn {
    pub header: String,
    pub field: ImportField,
}

#[derive(uniffi::Record)]
pub struct ImportRow {
    pub line: u32,
    pub title: String,
    pub secret: SecretData,
    /// The name Chjave proposes: "amazon".
    pub name: String,
    /// The folder Chjave proposes: "perso".
    pub folder: String,
    pub problem: Option<ImportProblem>,
}

#[derive(uniffi::Enum)]
pub enum ImportProblem {
    NotALogin,
    Empty,
}

/// One entry to write.
#[derive(uniffi::Record)]
pub struct ImportEntry {
    pub path: String,
    pub secret: SecretData,
}

/// A key pair known to GnuPG.
#[derive(uniffi::Record)]
pub struct KeyInfo {
    pub fingerprint: String,
    /// "Name <email>", as written in the key.
    pub user_id: String,
    pub created: Option<u64>,
    pub expires: Option<u64>,
    /// "ed25519", "rsa4096"… Empty when unknown.
    pub algorithm: String,
    /// The name to say: "Ada Example" for "Ada Example (work)
    /// <ada@example.com>", or the address when there is only that.
    pub name: String,
    pub email: Option<String>,
    /// The end of the fingerprint, enough to tell keys apart:
    /// "A828 3691 723D CDD4". Not to check whose key it is.
    pub short_id: String,
    /// The whole fingerprint, in the lines its owner reads aloud.
    pub spoken: Vec<String>,
}

impl KeyInfo {
    /// A key that is not here: only what `.gpg-id` says of it, an id or an
    /// address, which is then also the name to say.
    fn unknown(recipient: String) -> Self {
        let is_id = recipient.bytes().all(|byte| byte.is_ascii_hexdigit());
        let key = Self::from(gpg::Key {
            fingerprint: recipient.clone(),
            user_id: String::new(),
            created: None,
            expires: None,
            algorithm: String::new(),
        });
        Self {
            short_id: if is_id {
                key.short_id
            } else {
                recipient.clone()
            },
            spoken: Vec::new(),
            name: recipient,
            ..key
        }
    }
}

impl From<gpg::Key> for KeyInfo {
    fn from(key: gpg::Key) -> Self {
        Self {
            name: key.name().to_string(),
            email: key.email().map(str::to_string),
            short_id: key.short_id(),
            spoken: key.spoken(),
            fingerprint: key.fingerprint,
            user_id: key.user_id,
            created: key.created,
            expires: key.expires,
            algorithm: key.algorithm,
        }
    }
}

/// What a change of the history did.
#[derive(uniffi::Enum)]
pub enum ChangeKind {
    Added,
    Edited,
    Removed,
    /// The entry got another name, or moved to another folder.
    Renamed,
    /// Fields of an old version came back.
    Restored,
    /// A conflict was settled. `path` lists the entries, joined by ", ".
    Settled,
    /// Entries came from another password manager. `path` holds the number.
    Imported,
    /// Someone can now decrypt a folder. `path` is the folder ("/" for the
    /// store), `previous` the person.
    Shared,
    /// Someone was taken off a folder. `path` is the folder, `previous` the
    /// person.
    Unshared,
    /// `path` got its own repository, to be shared.
    Opened,
    /// `previous` joined the shared folder `path`: you, when it is empty.
    Joined,
    /// The shared folder `path` was taken off this store.
    Left,
    /// Files were added to the entry `path`. `fields` are their names.
    FileAdded,
    /// Files of the entry `path` got another content.
    FileReplaced,
    FileRemoved,
    /// A file of the entry `path` got another name, `fields`; `previous` is
    /// the one it had.
    FileRenamed,
    /// A commit Chjave did not write: only its message is known.
    Other,
}

/// A commit message, understood. See `chjave_core::change`.
#[derive(uniffi::Record)]
pub struct Change {
    pub kind: ChangeKind,
    /// The entry: "mindlet/github". Empty for `ChangeKind::Other`.
    pub path: String,
    /// The fields an edit touched: "password", "username", "url", "otp", "notes".
    pub fields: Vec<String>,
    /// For a rename, the name the entry had before. Empty otherwise.
    pub previous: String,
}

/// Facts about everything Chjave depends on. See `chjave_core::health`.
#[derive(uniffi::Record)]
pub struct Health {
    pub gpg_program: Option<String>,
    pub gpg_version: Option<String>,
    pub git_found: bool,
    pub git_version: Option<String>,
    pub store_path: String,
    pub store_exists: bool,
    pub entry_count: u32,
    /// The keys the store is encrypted for, as written in its `.gpg-id`.
    pub recipients: Vec<String>,
    /// Every key pair whose private half is on this machine.
    pub secret_keys: Vec<KeyInfo>,
    /// Those of `secret_keys` that can open the store.
    pub usable_keys: Vec<KeyInfo>,
    pub sync: SyncStatus,
}

// ------------------------------------------------------------------ the vault

/// An open password store, with the memory of what is used.
#[derive(uniffi::Object)]
pub struct Vault {
    store: Store,
    usage_file: PathBuf,
    /// The keys of a vault opened with `open_native`. Without it, GnuPG's.
    keyring: Option<Arc<openpgp::Keyring>>,
}

#[uniffi::export]
impl Vault {
    /// Opens the store. Both arguments are optional: without them, the store
    /// is where `pass` keeps it and Chjave's own data where the system says.
    #[uniffi::constructor]
    pub fn open(store_path: Option<String>, data_dir: Option<String>) -> Result<Arc<Self>> {
        let root = store_path.map_or_else(Store::default_root, PathBuf::from);
        let data = data_dir.map_or_else(usage::default_data_dir, PathBuf::from);
        Ok(Arc::new(Self {
            store: Store::open(root)?,
            usage_file: data.join("usage.json"),
            keyring: None,
        }))
    }

    /// Opens the store at `store_path` with OpenPGP and Git in this process:
    /// what the iPhone does, since it runs no other program. `keyring`
    /// decrypts; `access` reaches the remote.
    #[uniffi::constructor]
    pub fn open_native(
        store_path: String,
        data_dir: String,
        keyring: Arc<Keyring>,
        access: GitAccess,
    ) -> Result<Arc<Self>> {
        let crypto: Arc<dyn Crypto> = keyring.inner.clone();
        let backend = Backend::native(crypto, Arc::new(access.into()));
        Ok(Arc::new(Self {
            store: Store::open_with(store_path, backend)?,
            usage_file: PathBuf::from(data_dir).join("usage.json"),
            keyring: Some(keyring.inner.clone()),
        }))
    }

    pub fn store_path(&self) -> String {
        self.store.root().display().to_string()
    }

    /// Every entry, the most used first, then the others by path.
    pub fn entries(&self) -> Result<Vec<Entry>> {
        let usage = self.usage();
        let mut entries = self.store.entries()?;
        usage.sort(&mut entries, now());
        Ok(entries
            .into_iter()
            .map(|entry| Entry::annotated(entry, &usage))
            .collect())
    }

    /// The entries used last, newest first.
    pub fn recent(&self, limit: u32) -> Result<Vec<Entry>> {
        let usage = self.usage();
        let entries = self.store.entries()?;
        Ok(usage
            .recent(&entries, limit as usize)
            .into_iter()
            .map(|entry| Entry::annotated(entry, &usage))
            .collect())
    }

    /// Pins an entry, or takes the pin away. Kept on this machine, never in
    /// the store.
    pub fn set_favorite(&self, path: String, favorite: bool) {
        self.remember(|usage| usage.set_favorite(&path, favorite));
    }

    /// What `folder` holds, from what is known of its entries. "" is the
    /// store without its shared folders. Decrypts nothing.
    pub fn folder_overview(&self, folder: String) -> Result<FolderOverview> {
        let usage = self.usage();
        let mut entries = self.store.entries()?;
        if folder.is_empty() {
            let shared = self.store.space_folders()?;
            entries.retain(|entry| {
                !shared
                    .iter()
                    .any(|space| entry.path.starts_with(&format!("{space}/")))
            });
        }
        let found = overview::overview(&folder, &entries, &usage);
        let annotated = |entries: Vec<store::Entry>| -> Vec<Entry> {
            entries
                .into_iter()
                .map(|entry| Entry::annotated(entry, &usage))
                .collect()
        };
        Ok(FolderOverview {
            keys: annotated(found.keys),
            places: found
                .places
                .into_iter()
                .map(|place| Place {
                    folder: [folder.as_str(), &place.name]
                        .into_iter()
                        .filter(|part| !part.is_empty())
                        .collect::<Vec<_>>()
                        .join("/"),
                    accounts: annotated(place.accounts),
                    keys: place.keys as u32,
                    name: place.name,
                })
                .collect(),
            // A store without Git still has an overview.
            last_change: overview::last_change(&self.store, &folder)
                .ok()
                .flatten()
                .map(Commit::from),
        })
    }

    pub fn folders(&self) -> Result<Vec<String>> {
        Ok(self.store.folders()?)
    }

    pub fn contains(&self, path: String) -> bool {
        self.store.contains(&path)
    }

    /// Decrypts an entry. GnuPG may ask for the passphrase.
    pub fn read(&self, path: String) -> Result<SecretData> {
        let secret = self.store.read(&path)?;
        self.remember(|usage| usage.learn(&path, &secret));
        Ok(SecretData::from(&secret))
    }

    /// Notes that an entry was just used, so it comes first next time.
    pub fn mark_used(&self, path: String) {
        self.remember(|usage| usage.mark_used(&path, now()));
    }

    pub fn add(&self, path: String, secret: SecretData) -> Result<()> {
        let secret = Secret::from(secret);
        self.store.add(&path, &secret)?;
        self.remember(|usage| usage.learn(&path, &secret));
        Ok(())
    }

    /// Replaces the content of an entry. The old content is read first, to
    /// write in the history which fields changed (their names, not values).
    pub fn update(&self, path: String, secret: SecretData) -> Result<()> {
        let secret = Secret::from(secret);
        let before = self.store.read(&path)?;
        let changed = before.changed_fields(&secret);
        if changed.is_empty() {
            return Ok(());
        }
        self.store.update(&path, &secret, &changed)?;
        self.remember(|usage| usage.learn(&path, &secret));
        Ok(())
    }

    pub fn remove(&self, path: String) -> Result<()> {
        self.store.remove(&path)?;
        self.remember(|usage| usage.forget(&path));
        Ok(())
    }

    /// Gives an entry another name, or moves it to another folder. What
    /// Chjave knows of its use follows it.
    pub fn rename(&self, from: String, to: String) -> Result<()> {
        self.store.rename(&from, &to)?;
        self.remember(|usage| usage.rename(&from, &to));
        Ok(())
    }

    /// Gives a folder another name or place, with everything in it. What
    /// Chjave knows of each entry follows it. Returns how many moved.
    pub fn rename_folder(&self, from: String, to: String) -> Result<u32> {
        let renamed = self.store.rename_folder(&from, &to)?;
        self.remember(|usage| {
            for (from, to) in &renamed {
                usage.rename(from, to);
            }
        });
        Ok(renamed.len() as u32)
    }

    /// Who an entry is, or would be, encrypted for.
    pub fn recipients(&self, path: String) -> Result<Vec<String>> {
        Ok(self.store.recipients(&path)?)
    }

    /// Reads an export of another password manager, and proposes a name
    /// and a folder for each account. Writes nothing.
    pub fn preview_import(&self, text: String) -> Result<ImportPreview> {
        let text = Zeroizing::new(text);
        let folders = self.store.folders()?;
        let file = import::read(&text);
        Ok(ImportPreview {
            format: match file.format {
                import::Format::Apple => ImportFormat::Apple,
                import::Format::Bitwarden => ImportFormat::Bitwarden,
                import::Format::OnePassword => ImportFormat::OnePassword,
                import::Format::Chrome => ImportFormat::Chrome,
                import::Format::Firefox => ImportFormat::Firefox,
                import::Format::Other => ImportFormat::Other,
                import::Format::Unknown => ImportFormat::Unknown,
            },
            columns: file
                .columns
                .into_iter()
                .map(|(header, field)| ImportColumn {
                    header,
                    field: match field {
                        import::Field::Title => ImportField::Title,
                        import::Field::Url => ImportField::Url,
                        import::Field::Username => ImportField::Username,
                        import::Field::Password => ImportField::Password,
                        import::Field::Notes => ImportField::Notes,
                        import::Field::Otp => ImportField::Otp,
                        import::Field::Folder => ImportField::Folder,
                        import::Field::Kind => ImportField::Kind,
                    },
                })
                .collect(),
            rows: file
                .rows
                .iter()
                .map(|row| ImportRow {
                    line: row.line as u32,
                    title: row.title.clone(),
                    secret: SecretData::from(&row.secret),
                    name: import::propose_name(row),
                    folder: import::propose_folder(row, &folders),
                    problem: row.problem.map(|problem| match problem {
                        import::Problem::NotALogin => ImportProblem::NotALogin,
                        import::Problem::Empty => ImportProblem::Empty,
                    }),
                })
                .collect(),
        })
    }

    /// Writes the chosen entries in one change. Send it with `sync`.
    pub fn import(&self, entries: Vec<ImportEntry>) -> Result<()> {
        let entries: Vec<(String, Secret)> = entries
            .into_iter()
            .map(|entry| (entry.path, Secret::from(entry.secret)))
            .collect();
        self.store.import(&entries)?;
        self.remember(|usage| {
            for (path, secret) in &entries {
                usage.learn(path, secret);
            }
        });
        Ok(())
    }

    /// Decrypts every entry in memory and says what deserves a look:
    /// reused, weak or old passwords, websites without a second factor,
    /// the keys. Slow on a large store: call it off the main thread.
    pub fn audit(&self) -> Result<Audit> {
        Ok(audit::audit(&self.store, now())?.into())
    }

    /// The people an entry is, or would be, encrypted for. A key that is not
    /// here comes back with an empty `user_id`: only what `.gpg-id` says.
    pub fn readers(&self, path: String) -> Result<Vec<KeyInfo>> {
        let readers = share::readers(&self.store, &self.keys()?.into(), &path)?;
        Ok(readers
            .into_iter()
            .map(|person| match person.key {
                Some(key) => key.into(),
                None => KeyInfo::unknown(person.recipient),
            })
            .collect())
    }

    /// Who can decrypt `folder` ("" for the whole store).
    pub fn sharing(&self, folder: String) -> Result<FolderSharing> {
        let sharing = share::sharing(&self.store, &self.keys()?.into(), &folder)?;
        let people = sharing
            .people
            .iter()
            .map(|person| Person {
                name: person.name(),
                recipient: person.recipient.clone(),
                key: person.key.clone().map(KeyInfo::from),
                certified: sharing.checked(person),
                is_mine: person.is_mine,
            })
            .collect();
        Ok(FolderSharing {
            people,
            folder: sharing.folder,
            decided_by: sharing.decided_by,
        })
    }

    /// Every folder with its own `.gpg-id`. Reads files only: no GnuPG.
    pub fn shared_folders(&self) -> Result<Vec<SharedFolder>> {
        Ok(self
            .store
            .id_files()?
            .into_iter()
            .map(|(folder, keys)| SharedFolder {
                folder,
                keys: keys as u32,
            })
            .collect())
    }

    /// The keys in an exported public key, read without adding them to
    /// GnuPG: what to check before trusting one.
    pub fn read_public_key(&self, data: Vec<u8>) -> Result<Vec<KeyInfo>> {
        Ok(self
            .keys()?
            .read_keys(&data)?
            .into_iter()
            .map(KeyInfo::from)
            .collect())
    }

    /// Adds the key `fingerprint` from `data` to `folder`, once its owner
    /// read the fingerprint aloud. Encrypts the folder again; returns how
    /// many entries. Send it with `sync`.
    pub fn add_person(&self, folder: String, data: Vec<u8>, fingerprint: String) -> Result<u32> {
        let keys = self.keys()?;
        Ok(share::add(&self.store, &*keys, &folder, &data, &fingerprint)? as u32)
    }

    /// Takes `recipient` off `folder`; the commit lists `to_change`.
    /// Encrypts the folder again; returns how many entries.
    pub fn remove_person(
        &self,
        folder: String,
        recipient: String,
        to_change: Vec<String>,
    ) -> Result<u32> {
        let keys = self.keys()?;
        Ok(share::remove(&self.store, &*keys, &folder, &recipient, &to_change)? as u32)
    }

    /// The name Git signs your changes with, to tell them from the others.
    pub fn author(&self) -> Option<String> {
        self.store.repository().ok()?.author()
    }

    /// The last changes of the store and its spaces, newest first. With
    /// `path`, only the changes of that entry.
    pub fn history(&self, limit: u32, path: Option<String>) -> Result<Vec<Commit>> {
        let events = self.store.history(limit as usize, path.as_deref())?;
        Ok(events.into_iter().map(Commit::from).collect())
    }

    /// The versions of an entry, newest first, across its renames and its
    /// moves to folders with other readers.
    pub fn versions(&self, path: String) -> Result<Vec<Version>> {
        Ok(self
            .store
            .past(&path)?
            .into_iter()
            .map(Version::from)
            .collect())
    }

    /// Brings back an entry or a folder that was deleted, as it was just
    /// before. Gives the entries that are there again.
    pub fn undelete(&self, path: String) -> Result<Vec<String>> {
        Ok(self.store.undelete(&path)?)
    }

    /// Decrypts an entry as it was in a version. GnuPG may ask for the
    /// passphrase.
    pub fn read_version(&self, version: Version) -> Result<SecretData> {
        Ok(SecretData::from(
            &self.store.read_version(&version.path, &version.commit.id)?,
        ))
    }

    /// Brings back `fields` of an old version, as a new change. Gives the
    /// fields that really changed.
    pub fn restore(
        &self,
        path: String,
        version: Version,
        fields: Vec<String>,
    ) -> Result<Vec<String>> {
        let fields: Vec<&str> = fields.iter().map(String::as_str).collect();
        let changed = self.store.restore(&path, &(&version).into(), &fields)?;
        if !changed.is_empty() {
            let secret = self.store.read(&path)?;
            self.remember(|usage| usage.learn(&path, &secret));
        }
        Ok(changed.into_iter().map(str::to_string).collect())
    }

    /// After a sync stopped on a conflict: the entries both sides changed.
    pub fn conflicts(&self) -> Result<Vec<Conflict>> {
        let side = |path: &str, side: Option<git::Side>| {
            side.map(|side| Version {
                commit: Commit {
                    space: self
                        .store
                        .space_of(path)
                        .map_or_else(|_| String::new(), |space| space.folder),
                    id: side.tip,
                    author: side.last.author,
                    date: side.last.date,
                    message: side.last.message,
                },
                path: path.to_string(),
            })
        };
        Ok(self
            .store
            .conflicts()?
            .into_iter()
            .map(|conflict| Conflict {
                mine: side(&conflict.path, conflict.mine),
                theirs: side(&conflict.path, conflict.theirs),
                base: side(&conflict.path, conflict.base),
                path: conflict.path,
            })
            .collect())
    }

    /// Settles a conflict as chosen, in one commit. Send it with `sync`.
    pub fn settle(&self, settlements: Vec<Settlement>) -> Result<()> {
        let choices: Vec<(String, Option<Secret>)> = settlements
            .into_iter()
            .map(|settlement| (settlement.path, settlement.secret.map(Secret::from)))
            .collect();
        self.store.settle(&choices)?;
        for (path, secret) in &choices {
            match secret {
                Some(secret) => self.remember(|usage| usage.learn(path, secret)),
                None => self.remember(|usage| usage.forget(path)),
            }
        }
        Ok(())
    }

    /// The changes waiting to be sent, newest first.
    pub fn unsent(&self) -> Result<Vec<Commit>> {
        let events = self.store.unsent()?;
        Ok(events.into_iter().map(Commit::from).collect())
    }
}

impl Vault {
    /// Who holds the keys of people: this process, or GnuPG.
    fn keys(&self) -> Result<Arc<dyn Keys>> {
        Ok(match &self.keyring {
            Some(keyring) => keyring.clone(),
            None => Arc::new(Gpg::find()?),
        })
    }

    fn usage(&self) -> Usage {
        Usage::load(&self.usage_file)
    }

    /// Changes the usage file. A write that fails costs the order of the
    /// list or a pin, which is not worth interrupting anyone.
    fn remember(&self, change: impl FnOnce(&mut Usage)) {
        let _ = Usage::update(&self.usage_file, change);
    }
}

// ------------------------------------------------------------------ the keyring

/// The OpenPGP keys of this device, for a vault opened with `open_native`:
/// the person's own private keys, and the public keys of the people they
/// share folders with. Nothing is written to disk here: the app keeps the
/// exports in the keychain and imports them at each launch.
#[derive(uniffi::Object)]
pub struct Keyring {
    inner: Arc<openpgp::Keyring>,
}

#[uniffi::export]
impl Keyring {
    #[uniffi::constructor]
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            inner: Arc::new(openpgp::Keyring::new()),
        })
    }

    /// Adds the private keys of an export (`gpg --armor --export-secret-keys`).
    /// They stay locked until `unlock`.
    pub fn import_secret_keys(&self, data: Vec<u8>) -> Result<Vec<KeyInfo>> {
        let data = Zeroizing::new(data);
        Ok(keys(self.inner.import_secret_keys(&data)?))
    }

    /// Adds the public keys of an export (`gpg --armor --export`).
    pub fn import_public_keys(&self, data: Vec<u8>) -> Result<Vec<KeyInfo>> {
        Ok(keys(self.inner.import_public_keys(&data)?))
    }

    pub fn secret_keys(&self) -> Vec<KeyInfo> {
        keys(self.inner.secret_keys())
    }

    pub fn public_keys(&self) -> Vec<KeyInfo> {
        keys(self.inner.public_keys())
    }

    /// The public key `fingerprint`, as text: what the app keeps of a
    /// person whose key was checked, to give back at the next launch.
    pub fn public_key_text(&self, fingerprint: String) -> Result<Vec<u8>> {
        Ok(self.inner.public_key_text(&fingerprint)?)
    }

    pub fn is_locked(&self) -> bool {
        self.inner.is_locked()
    }

    /// Opens the private keys with their passphrase, until `lock`.
    pub fn unlock(&self, passphrase: String) -> Result<()> {
        let passphrase = Zeroizing::new(passphrase);
        Ok(self.inner.unlock(&passphrase)?)
    }

    /// Forgets the opened keys: nothing decrypts until `unlock`.
    pub fn lock(&self) {
        self.inner.lock();
    }

    /// Forgets every key.
    pub fn clear(&self) {
        self.inner.clear();
    }
}

fn keys(keys: Vec<gpg::Key>) -> Vec<KeyInfo> {
    keys.into_iter().map(KeyInfo::from).collect()
}

/// The keys in an OpenPGP export, read without keeping them: what to show
/// before importing it. Private keys are listed by their public half.
#[uniffi::export]
pub fn read_openpgp_keys(data: Vec<u8>) -> Result<Vec<KeyInfo>> {
    Ok(keys(openpgp::read_keys(&data)?))
}

// ------------------------------------------------------------------ Git access

/// How this device reaches the remote of the store, for `open_native` and
/// `clone_store_native`. Every field may be absent.
#[derive(uniffi::Record)]
pub struct GitAccess {
    /// The device's own SSH key, in the OpenSSH format, for `git@…` remotes.
    pub ssh_private_key: Option<String>,
    pub ssh_public_key: Option<String>,
    /// A login and token, for `https://` remotes.
    pub https_username: Option<String>,
    pub https_token: Option<String>,
    /// The file that keeps the identities of the SSH servers met.
    pub known_hosts: Option<String>,
    /// Who signs the changes made here: the name and email of the key.
    pub author_name: Option<String>,
    pub author_email: Option<String>,
    /// How each shared folder is reached. All of them are listed here: a
    /// remote that is not gets the key and the token above.
    #[uniffi(default = [])]
    pub remotes: Vec<RemoteAccess>,
}

/// The key or the token of one remote, given to no other.
#[derive(uniffi::Record)]
pub struct RemoteAccess {
    pub url: String,
    pub ssh_private_key: Option<String>,
    pub ssh_public_key: Option<String>,
    pub https_username: Option<String>,
    pub https_token: Option<String>,
}

fn ssh_key(private: Option<String>, public: Option<String>) -> Option<git::SshKey> {
    private.map(|private| git::SshKey {
        private: Zeroizing::new(private),
        public: public.unwrap_or_default(),
    })
}

fn https_login(username: Option<String>, token: Option<String>) -> Option<git::HttpsLogin> {
    token.map(|token| git::HttpsLogin {
        username: username.unwrap_or_default(),
        token: Zeroizing::new(token),
    })
}

impl From<GitAccess> for git::Access {
    fn from(access: GitAccess) -> Self {
        let author = access.author_name.zip(access.author_email);
        let remotes = access.remotes.into_iter().map(|remote| git::RemoteLogin {
            url: remote.url,
            ssh: ssh_key(remote.ssh_private_key, remote.ssh_public_key),
            https: https_login(remote.https_username, remote.https_token),
        });
        Self {
            ssh: ssh_key(access.ssh_private_key, access.ssh_public_key),
            https: https_login(access.https_username, access.https_token),
            remotes: remotes.collect(),
            known_hosts: access.known_hosts.map(PathBuf::from),
            author,
        }
    }
}

/// Copies the store at `url` to `store_path`, with Git in this process.
/// Returns the number of entries it holds.
#[uniffi::export]
pub fn clone_store_native(url: String, store_path: String, access: GitAccess) -> Result<u32> {
    let access = Arc::new(git::Access::from(access));
    git::Repository::clone_with(&url, &store_path, access)?.settle_branch()?;
    Ok(Store::open(store_path)?.entries()?.len() as u32)
}

/// An SSH key pair, in the OpenSSH formats.
#[derive(uniffi::Record)]
pub struct SshKeyPair {
    /// To keep in the keychain. Never shown.
    pub private_key: String,
    /// "ssh-ed25519 AAAA… comment": what to add to the remote.
    pub public_key: String,
    /// "SHA256:…", as GitHub shows it.
    pub fingerprint: String,
}

/// Makes the device's own SSH key: Ed25519, without a passphrase (the
/// keychain protects it). `comment` names the device to whoever reads the
/// list of keys on the remote.
#[uniffi::export]
pub fn generate_ssh_key(comment: String) -> Result<SshKeyPair> {
    let pair = chjave_core::ssh::generate(&comment)?;
    Ok(SshKeyPair {
        private_key: pair.private.to_string(),
        public_key: pair.public,
        fingerprint: pair.fingerprint,
    })
}

/// The public half and fingerprint of a private SSH key.
#[uniffi::export]
pub fn ssh_public_key(private_key: String) -> Result<SshKeyPair> {
    let private_key = Zeroizing::new(private_key);
    let (public_key, fingerprint) = chjave_core::ssh::public_of(&private_key)?;
    Ok(SshKeyPair {
        private_key: String::new(),
        public_key,
        fingerprint,
    })
}

// ------------------------------------------------------------------ functions

/// `export NAME='value'`, quoted for any POSIX shell.
#[uniffi::export]
pub fn export_line(name: String, value: String) -> String {
    dev::export_line(&name, &value)
}

/// True for a name a shell accepts as a variable.
#[uniffi::export]
pub fn is_variable_name(name: String) -> bool {
    dev::is_variable_name(&name)
}

/// A variable name for an entry: "STRIPE_TEST" for "mindlet/dev/stripe-test".
#[uniffi::export]
pub fn variable_for(path: String) -> String {
    dev::variable_for(&path)
}

/// Days from the day of `unix_seconds` (UTC) to `expires`: negative once
/// past, 0 on the day itself. Nil when the date cannot be read.
#[uniffi::export]
pub fn days_until(expires: String, unix_seconds: u64) -> Option<i64> {
    let day = dev::Day::parse(&expires)?;
    Some(day.days() - dev::Day::from_unix(unix_seconds).days())
}

/// Whether to remind someone now of a secret that expires on `expires`,
/// `last` being when they were last reminded of it.
#[uniffi::export]
pub fn reminds_of_expiry(expires: String, last: Option<u64>, unix_seconds: u64) -> bool {
    dev::Day::parse(&expires).is_some_and(|day| {
        let last = last.map(dev::Day::from_unix);
        dev::reminds(day, last, dev::Day::from_unix(unix_seconds))
    })
}

/// True when `text` is a date `expires:` can hold: "2027-03-01".
#[uniffi::export]
pub fn is_day(text: String) -> bool {
    dev::Day::parse(&text).is_some()
}

/// Whether an entry or a folder can have this name, said without what is
/// above it: the core refuses the others.
#[uniffi::export]
pub fn is_valid_name(name: String) -> bool {
    store::is_valid_name(&name)
}

/// The same for a whole path, "clients/aurore/github".
#[uniffi::export]
pub fn is_valid_path(path: String) -> bool {
    store::is_valid_path(&path)
}

/// The version of the core this app was built with: "0.1.0".
#[uniffi::export]
pub fn core_version() -> String {
    chjave_core::VERSION.to_string()
}

/// Where the store is unless told otherwise.
#[uniffi::export]
pub fn default_store_path() -> String {
    Store::default_root().display().to_string()
}

/// Where Chjave keeps its own files: `$CHJAVE_DATA_DIR`, else the place the
/// system reserves for that.
#[uniffi::export]
pub fn default_data_dir() -> String {
    usage::default_data_dir().display().to_string()
}

/// Reads a commit message of the store: what happened, to which entry.
#[uniffi::export]
pub fn describe_change(commit: Commit) -> Change {
    let event = space::Event {
        space: commit.space,
        commit: git::Commit {
            id: commit.id,
            author: commit.author,
            date: commit.date,
            message: commit.message,
        },
    };
    let change = event.change();
    Change {
        kind: match change.kind {
            change::Kind::Added => ChangeKind::Added,
            change::Kind::Edited => ChangeKind::Edited,
            change::Kind::Removed => ChangeKind::Removed,
            change::Kind::Renamed => ChangeKind::Renamed,
            change::Kind::Restored => ChangeKind::Restored,
            change::Kind::Settled => ChangeKind::Settled,
            change::Kind::Imported => ChangeKind::Imported,
            change::Kind::Shared => ChangeKind::Shared,
            change::Kind::Unshared => ChangeKind::Unshared,
            change::Kind::Opened => ChangeKind::Opened,
            change::Kind::Joined => ChangeKind::Joined,
            change::Kind::Left => ChangeKind::Left,
            change::Kind::FileAdded => ChangeKind::FileAdded,
            change::Kind::FileReplaced => ChangeKind::FileReplaced,
            change::Kind::FileRemoved => ChangeKind::FileRemoved,
            change::Kind::FileRenamed => ChangeKind::FileRenamed,
            change::Kind::Other => ChangeKind::Other,
        },
        path: change.path,
        fields: change.fields,
        previous: change.previous,
    }
}

/// Keeps the entries that match `query`, best first. An empty query keeps
/// everything, in the order given.
#[uniffi::export]
pub fn search_entries(entries: Vec<Entry>, query: String) -> Vec<SearchHit> {
    let core: Vec<store::Entry> = entries.iter().map(Entry::to_core).collect();
    let mut by_path: HashMap<String, Entry> = entries
        .into_iter()
        .map(|entry| (entry.path.clone(), entry))
        .collect();
    search::search(&core, &query)
        .into_iter()
        .filter_map(|hit| {
            Some(SearchHit {
                folder_positions: hit
                    .folder_positions()
                    .into_iter()
                    .map(|position| position as u32)
                    .collect(),
                name_positions: hit
                    .name_positions()
                    .into_iter()
                    .map(|position| position as u32)
                    .collect(),
                entry: by_path.remove(&hit.entry.path)?,
            })
        })
        .collect()
}

/// The two-factor code valid at `unix_seconds` for an `otpauth://` address.
#[uniffi::export]
pub fn otp_code(uri: String, unix_seconds: u64) -> Result<OtpCode> {
    let totp = Totp::from_uri(&uri)?;
    let code = totp.code_at(unix_seconds);
    Ok(OtpCode {
        code: code.code,
        remaining: code.remaining,
        period: code.period,
        issuer: totp.issuer.clone(),
        account: totp.account.clone(),
    })
}

/// The `otpauth://` address for what was pasted: an address, kept as it
/// is, or the secret alone, named after `issuer`.
#[uniffi::export]
pub fn otp_address(text: String, issuer: String) -> Result<String> {
    Ok(chjave_core::otp::address(&text, &issuer)?)
}

#[uniffi::export]
pub fn generate_password(recipe: PasswordRecipe) -> GeneratedPassword {
    let recipe = match recipe {
        PasswordRecipe::Random {
            length,
            digits,
            symbols,
            avoid_lookalikes,
        } => Recipe::Random {
            length,
            digits,
            symbols,
            avoid_lookalikes,
        },
        PasswordRecipe::Pin { length } => Recipe::Pin { length },
    };
    let generated = generate::generate(&recipe);
    GeneratedPassword {
        strength: generate::strength(generated.entropy_bits).into(),
        entropy_bits: generated.entropy_bits,
        password: generated.password,
    }
}

/// A rough guess of the strength of a password someone typed.
#[uniffi::export]
pub fn estimate_strength(password: String) -> PasswordStrength {
    let entropy_bits = generate::estimate_entropy(&password);
    PasswordStrength {
        entropy_bits,
        strength: generate::strength(entropy_bits).into(),
    }
}

/// Looks at GnuPG, the store, the keys and Git. Never fails, never asks
/// for a passphrase.
#[uniffi::export]
pub fn inspect_health(store_path: Option<String>) -> Health {
    let root = store_path.map_or_else(Store::default_root, PathBuf::from);
    let health = health::inspect(Path::new(&root));
    Health {
        gpg_program: health
            .gpg_program
            .map(|program| program.display().to_string()),
        gpg_version: health.gpg_version,
        git_found: health.git_found,
        git_version: health.git_version,
        store_path: health.store_path.display().to_string(),
        store_exists: health.store_exists,
        entry_count: health.entry_count as u32,
        recipients: health.recipients,
        secret_keys: health.secret_keys.into_iter().map(KeyInfo::from).collect(),
        usable_keys: health.usable_keys.into_iter().map(KeyInfo::from).collect(),
        sync: health.sync.into(),
    }
}

/// Creates an empty store at `store_path` (the default one if absent),
/// encrypted for `recipients`, as a Git repository.
#[uniffi::export]
pub fn create_store(store_path: Option<String>, recipients: Vec<String>) -> Result<()> {
    let root = store_path.map_or_else(Store::default_root, PathBuf::from);
    Store::create(root, &recipients, true)?;
    Ok(())
}

/// Copies the store at the Git address `url` to `store_path` (the default
/// one if absent). Returns the number of entries it holds.
#[uniffi::export]
pub fn clone_store(url: String, store_path: Option<String>) -> Result<u32> {
    let root = store_path.map_or_else(Store::default_root, PathBuf::from);
    // A remote whose default branch does not exist clones empty: take its only branch.
    git::Repository::clone_from(&url, &root)?.settle_branch()?;
    Ok(Store::open(root)?.entries()?.len() as u32)
}

/// Creates a key pair. GnuPG asks for its passphrase in its own dialog.
#[uniffi::export]
pub fn generate_key(name: String, email: String) -> Result<KeyInfo> {
    let key = Gpg::find()?.generate_key(&name, &email, gpg::Protection::Passphrase)?;
    Ok(key.into())
}

/// Writes the backup of a private key to `file`. It stays protected by the
/// passphrase of the key.
#[uniffi::export]
pub fn export_secret_key(fingerprint: String, file: String) -> Result<()> {
    Ok(Gpg::find()?.export_secret_key(&fingerprint, Path::new(&file))?)
}

/// Writes a public key to `file`: what someone needs to share a folder with
/// its owner. It opens nothing.
#[uniffi::export]
pub fn export_public_key(fingerprint: String, file: String) -> Result<()> {
    Ok(Gpg::find()?.export_public_key(&fingerprint, Path::new(&file))?)
}

/// Reads a key backup into GnuPG. Returns the key pairs it brought.
#[uniffi::export]
pub fn import_keys(file: String) -> Result<Vec<KeyInfo>> {
    let keys = Gpg::find()?.import_keys(Path::new(&file))?;
    Ok(keys.into_iter().map(KeyInfo::from).collect())
}
