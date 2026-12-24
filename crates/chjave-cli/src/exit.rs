//! How a command ends: a number for scripts, a reason for people.
//!
//! One number per family of failure, so that a script can react without
//! reading the text. `chjave help codes` prints this table.

use std::process::ExitCode;

use chjave_core::Error;

use crate::commands::sync::NotSynced;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exit {
    Ok = 0,
    /// Anything that fits no family below.
    Error = 1,
    /// The command was not written correctly.
    Usage = 2,
    /// The entry does not exist.
    NotFound = 3,
    /// The key is locked or missing.
    Key = 4,
    /// The remote cannot be reached.
    Remote = 5,
    /// The same entry changed on both sides.
    Conflict = 6,
    /// `chjave run` could not start the program: not found, or not
    /// allowed to run. The number shells give.
    NotStarted = 127,
    /// Stopped with ctrl-c: 128 + the number of the signal, as shells do.
    Interrupted = 130,
}

impl From<Exit> for ExitCode {
    fn from(exit: Exit) -> Self {
        ExitCode::from(exit as u8)
    }
}

/// Why a command stopped.
#[derive(Debug)]
pub enum Failure {
    /// Something the core reported. `errors` explains it to the person.
    Core(Error),
    /// A sync that failed when the store has several repositories: which
    /// ones, and why.
    InSpaces(NotSynced),
    /// The entry has no two-factor code. The core's `NoOtp` does not say
    /// which entry, so this one does.
    NoOtp { path: String },
    /// The command line cannot work as written. The text is already
    /// translated.
    Usage(String),
    /// Any other problem, already translated, with its family. `detail`
    /// is what the system said, shown greyed below our own sentence.
    Message {
        text: String,
        detail: Option<String>,
        exit: Exit,
    },
    /// Everything was already said on screen: only the number is left.
    Quiet(Exit),
}

impl Failure {
    pub fn message(text: impl Into<String>) -> Self {
        Failure::Message {
            text: text.into(),
            detail: None,
            exit: Exit::Error,
        }
    }

    pub fn not_found(text: impl Into<String>) -> Self {
        Failure::Message {
            text: text.into(),
            detail: None,
            exit: Exit::NotFound,
        }
    }

    pub fn with_detail(text: impl Into<String>, detail: impl Into<String>) -> Self {
        Failure::Message {
            text: text.into(),
            detail: Some(detail.into()),
            exit: Exit::Error,
        }
    }

    pub fn exit(&self) -> Exit {
        match self {
            Failure::Core(error) | Failure::InSpaces(NotSynced { error, .. }) => family(error),
            Failure::NoOtp { .. } => Exit::Error,
            Failure::Usage(_) => Exit::Usage,
            Failure::Message { exit, .. } | Failure::Quiet(exit) => *exit,
        }
    }
}

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        Failure::Core(error)
    }
}

/// What every command returns: how it ended, or why it could not.
pub type Outcome = Result<Exit, Failure>;

/// The family of a core error.
fn family(error: &Error) -> Exit {
    match error {
        Error::EntryNotFound { .. } | Error::AttachmentNotFound { .. } => Exit::NotFound,
        Error::InvalidName { .. } | Error::InvalidAttachmentName { .. } => Exit::Usage,
        Error::KeyMissing { .. }
        | Error::KeyLocked { .. }
        | Error::NoRecipients
        | Error::RecipientUnusable { .. }
        | Error::PublicKeyMissing { .. }
        | Error::NoKeyFound
        | Error::LastOwnKey => Exit::Key,
        Error::Offline
        | Error::NoRemote
        | Error::NotARepository
        | Error::AccessDenied { .. }
        | Error::HostKeyChanged { .. } => Exit::Remote,
        Error::RemoteNotEmpty | Error::Unsent | Error::GitHub { .. } => Exit::Remote,
        Error::Conflict => Exit::Conflict,
        Error::StoreMissing { .. }
        | Error::StoreUnreadable { .. }
        | Error::EntryExists { .. }
        | Error::AttachmentExists { .. }
        | Error::AttachmentTooBig { .. }
        | Error::GpgMissing
        | Error::Gpg { .. }
        | Error::OpenPgp { .. }
        | Error::NoOtp
        | Error::InvalidOtp { .. }
        | Error::GitMissing
        | Error::Git { .. }
        | Error::SpaceOverlap { .. }
        | Error::NotAStore
        | Error::Io(_) => Exit::Error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_family_has_its_number() {
        let code = |error: Error| Failure::from(error).exit() as u8;
        assert_eq!(code(Error::EntryNotFound { path: "x".into() }), 3);
        assert_eq!(code(Error::KeyLocked { detail: "x".into() }), 4);
        assert_eq!(code(Error::KeyMissing { key: "x".into() }), 4);
        assert_eq!(code(Error::Offline), 5);
        assert_eq!(code(Error::Conflict), 6);
        assert_eq!(code(Error::GpgMissing), 1);
        assert_eq!(Failure::Usage(String::new()).exit() as u8, 2);
        assert_eq!(Exit::Interrupted as u8, 130);
        assert_eq!(Exit::NotStarted as u8, 127);
    }
}
