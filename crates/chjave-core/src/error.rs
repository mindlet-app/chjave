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

    #[error(transparent)]
    Io(#[from] io::Error),
}
