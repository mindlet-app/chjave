//! Everything that can go wrong, by name.
//!
//! The interfaces translate these for people. They never show the English
//! text below as is: it is there for logs and for developers.

use std::io;
use std::path::PathBuf;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    // --- the store
    #[error("there is no password store at {}", path.display())]
    StoreMissing { path: PathBuf },
    #[error("the password store at {} cannot be read: {source}", path.display())]
    StoreUnreadable { path: PathBuf, source: io::Error },
    #[error("no entry is named {path}")]
    EntryNotFound { path: String },
    #[error("an entry named {path} already exists")]
    EntryExists { path: String },
    #[error("{path} is not a valid entry name")]
    InvalidName { path: String },

    // --- the files of an entry
    #[error("no file is named {name}")]
    AttachmentNotFound { name: String },
    #[error("a file named {name} is already there")]
    AttachmentExists { name: String },
    #[error("{name:?} is not a valid file name")]
    InvalidAttachmentName { name: String },
    /// Git would keep it for ever, for everybody.
    #[error("the file is too big: {size} bytes")]
    AttachmentTooBig { size: u64 },

    // --- shared folders
    /// A folder with its own repository cannot hold another, nor be in one.
    #[error("{path} overlaps a folder with its own repository")]
    SpaceOverlap { path: String },
    /// A repository without a `.gpg-id`: it holds no password folder.
    #[error("this repository is not a password store")]
    NotAStore,
    /// The remote already holds something: linking it would mix two histories.
    #[error("the remote repository is not empty")]
    RemoteNotEmpty,
    /// Leaving a folder would lose changes nobody else has.
    #[error("some changes were not sent yet")]
    Unsent,
    #[error("GitHub refused: {message}")]
    GitHub { message: String },

    // --- GnuPG
    #[error("GnuPG is not installed")]
    GpgMissing,
    /// The file is encrypted for a key whose private half is not here.
    #[error("the private key {key} is not on this machine")]
    KeyMissing { key: String },
    /// The passphrase was not given: cancelled, wrong, or nothing could ask.
    #[error("the private key is locked: {detail}")]
    KeyLocked { detail: String },
    /// No `.gpg-id` says who the entry should be encrypted for.
    #[error("the store does not say who to encrypt for")]
    NoRecipients,
    /// A file given as a public key holds none.
    #[error("no public key was found")]
    NoKeyFound,
    /// Taking this key away would leave a folder nobody here can open.
    #[error("no key of yours would be left to open this folder")]
    LastOwnKey,
    #[error("the public key {key} cannot be used to encrypt")]
    RecipientUnusable { key: String },
    #[error("GnuPG failed: {message}")]
    Gpg { message: String },
    /// A `.gpg-id` names a key whose public half this device does not have.
    #[error("the public key {key} is not on this device")]
    PublicKeyMissing { key: String },
    /// A key or a message this OpenPGP implementation cannot read.
    #[error("OpenPGP: {message}")]
    OpenPgp { message: String },

    // --- two-factor codes
    #[error("this entry has no two-factor code")]
    NoOtp,
    #[error("the two-factor setup is not valid: {reason}")]
    InvalidOtp { reason: String },

    // --- Git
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
    /// The remote was reached, and refused the key or the token.
    #[error("the remote refused access: {detail}")]
    AccessDenied { detail: String },
    /// The server answered with another identity than the one known for
    /// it: someone may be in between.
    #[error("the identity of {host} is not the one known")]
    HostKeyChanged { host: String },

    #[error(transparent)]
    Io(#[from] io::Error),
}
