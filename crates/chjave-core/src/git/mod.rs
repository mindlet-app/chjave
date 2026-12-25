//! Keeping the store in step with its remote.
//!
//! A `pass` store is a Git repository: each change is a commit. Chjave
//! commits after every change, then pulls and pushes.
//!
//! Two engines do the work, with the same results. On the Mac and in the
//! command line, the `git` program ([`program`]), the one a person runs
//! in a terminal. On the iPhone, which starts no other program, libgit2 in
//! this process ([`library`], with the `native` feature).

use std::path::{Path, PathBuf};
#[cfg(feature = "native")]
use std::sync::Arc;

use crate::clock;
use crate::error::Result;

#[cfg(feature = "native")]
mod library;
mod program;

#[cfg(feature = "native")]
pub use library::{Access, HttpsLogin, RemoteLogin, SshKey};

/// Where the store stands against its remote. Reading it never uses the
/// network: `behind` is what the last sync learned.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SyncStatus {
    pub is_repository: bool,
    /// "origin/main", when the branch follows a remote one.
    pub upstream: Option<String>,
    /// The address of the remote, without any password it may contain.
    pub remote_url: Option<String>,
    pub branch: Option<String>,
    /// Commits made here that the remote does not have yet.
    pub ahead: u32,
    /// Commits the remote has that are not here yet.
    pub behind: u32,
    /// Files changed in the store but not committed.
    pub uncommitted: u32,
    /// Unix time of the last exchange with the remote.
    pub last_sync: Option<u64>,
}

/// What a sync did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SyncReport {
    /// Changes received from the remote, newest first.
    pub received: Vec<Commit>,
    /// Changes sent to the remote, newest first.
    pub sent: Vec<Commit>,
}

/// One state of an entry in the history: the change that made it, and the
/// name of its file at that moment, which a rename may have changed since.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    pub commit: Commit,
    /// Relative to the store: "mindlet/github.gpg".
    pub file: String,
}

/// A file both sides changed since they last agreed: this Mac, and the
/// remote. Git cannot merge two encrypted files: a person has to choose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conflict {
    /// Relative to the store: "mindlet/ovh.gpg".
    pub file: String,
    /// This Mac's side. None when it deleted the file.
    pub mine: Option<Side>,
    /// The remote's side. None when it deleted the file.
    pub theirs: Option<Side>,
    /// The file where both sides last agreed. None when it did not exist
    /// yet: what each side changed is measured against it.
    pub base: Option<Side>,
}

/// One side of a conflict.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Side {
    /// The commit at the tip of this side: where to read the file.
    pub tip: String,
    /// The last change of the file on this side: who, when, what.
    pub last: Commit,
}

/// One change in the history of the store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit {
    pub id: String,
    pub author: String,
    /// Unix time.
    pub date: u64,
    pub message: String,
}

/// The Git repository of a store.
#[derive(Debug, Clone)]
pub struct Repository {
    engine: Engine,
}

#[derive(Debug, Clone)]
enum Engine {
    Program(program::Program),
    #[cfg(feature = "native")]
    Library(library::Library),
}

/// Calls the same method on whichever engine the repository uses.
macro_rules! dispatch {
    ($self:ident . $method:ident ( $($argument:expr),* )) => {
        match &$self.engine {
            Engine::Program(engine) => engine.$method($($argument),*),
            #[cfg(feature = "native")]
            Engine::Library(engine) => engine.$method($($argument),*),
        }
    };
}

impl Repository {
    /// The repository at `root`, worked on by the `git` program. Fails if
    /// Git is not installed.
    pub fn at(root: impl Into<PathBuf>) -> Result<Self> {
        Ok(Self {
            engine: Engine::Program(program::Program::at(root)?),
        })
    }

    /// Copies the repository at `url` into `destination`, which must not
    /// exist yet or be empty. This is how a store arrives on a new machine.
    pub fn clone_from(url: &str, destination: impl Into<PathBuf>) -> Result<Self> {
        Ok(Self {
            engine: Engine::Program(program::Program::clone_from(url, destination)?),
        })
    }

    /// The repository at `root`, worked on in this process, reaching its
    /// remote with `access`.
    #[cfg(feature = "native")]
    pub fn library(root: impl Into<PathBuf>, access: Arc<Access>) -> Self {
        Self {
            engine: Engine::Library(library::Library::at(root, access)),
        }
    }

    /// [`Repository::clone_from`], in this process.
    #[cfg(feature = "native")]
    pub fn clone_with(
        url: &str,
        destination: impl Into<PathBuf>,
        access: Arc<Access>,
    ) -> Result<Self> {
        Ok(Self {
            engine: Engine::Library(library::Library::clone_from(url, destination, access)?),
        })
    }

    /// Puts the files of a fresh clone in place when Git left the folder
    /// empty: the remote names a default branch it does not have. With
    /// exactly one branch on the remote there is no doubt about which one
    /// is meant. Returns whether a commit is checked out.
    pub fn settle_branch(&self) -> Result<bool> {
        dispatch!(self.settle_branch())
    }

    pub fn exists(&self) -> bool {
        dispatch!(self.exists())
    }

    /// "2.47.1", or "libgit2 1.9.7": for diagnostics.
    pub fn version(&self) -> Result<String> {
        dispatch!(self.version())
    }

    /// Turns the store into a repository.
    pub fn init(&self) -> Result<()> {
        dispatch!(self.init())
    }

    /// Reads the state of the repository. No network.
    pub fn status(&self) -> Result<SyncStatus> {
        dispatch!(self.status())
    }

    /// The address of the remote, without any password it may contain. The
    /// same as in `status`, when nothing else is asked.
    pub fn remote_url(&self) -> Option<String> {
        dispatch!(self.remote_url())
    }

    /// Records a change: stages `paths` (added, changed or removed) and
    /// commits them. Does nothing if the store is not a repository.
    pub fn commit(&self, paths: &[&Path], message: &str) -> Result<()> {
        dispatch!(self.commit(paths, message))
    }

    /// Stops following `folder`, whose files stay on disk, and records it
    /// with the changes of `paths` in one commit.
    pub fn forget(&self, folder: &str, paths: &[&Path], message: &str) -> Result<()> {
        dispatch!(self.forget(folder, paths, message))
    }

    /// Links the repository to the empty one at `url`, and sends everything
    /// there. If that fails, it is not linked.
    pub fn connect(&self, url: &str) -> Result<()> {
        dispatch!(self.connect(url))
    }

    /// Keeps a setting in this repository alone: "credential.helper".
    pub fn configure(&self, name: &str, value: &str) -> Result<()> {
        dispatch!(self.configure(name, value))
    }

    /// Receives what the remote has, then sends what it lacks.
    pub fn sync(&self) -> Result<SyncReport> {
        dispatch!(self.sync())
    }

    /// The last `limit` changes, newest first. With `path`, only the changes
    /// that touched this file or folder of the store.
    pub fn log(&self, limit: usize, path: Option<&Path>) -> Result<Vec<Commit>> {
        dispatch!(self.log(limit, path))
    }

    /// The versions of one file, newest first, across its renames. The
    /// change that deleted it is not a version: there is nothing to read.
    pub fn versions(&self, file: &Path) -> Result<Vec<Version>> {
        dispatch!(self.versions(file))
    }

    /// Every commit, newest first, with the files it touched: what the
    /// health check reads to date each password. Merges are left out.
    pub fn touched(&self) -> Result<Vec<(Commit, Vec<String>)>> {
        dispatch!(self.touched())
    }

    /// Every time someone was taken off a folder, newest first, with the
    /// passwords the commit said to change ("Change clients/ovh" lines).
    pub fn unshared(&self) -> Result<Vec<(Commit, Vec<String>)>> {
        dispatch!(self.unshared())
    }

    /// The files this machine and the remote both changed since they
    /// parted, and differently. Reads what the last sync fetched.
    pub fn conflicts(&self) -> Result<Vec<Conflict>> {
        dispatch!(self.conflicts())
    }

    /// Starts merging the remote into this machine's history, without
    /// committing: the files both sides changed are left to `stage`.
    pub fn begin_merge(&self) -> Result<()> {
        dispatch!(self.begin_merge())
    }

    /// Stages a file as settled: written again, or removed.
    pub fn stage(&self, file: &Path, exists: bool) -> Result<()> {
        dispatch!(self.stage(file, exists))
    }

    /// Ends the merge with `message`, if nothing is left unsettled.
    /// Otherwise gives up the merge, leaving the store as it was.
    pub fn finish_merge(&self, message: &str) -> Result<()> {
        dispatch!(self.finish_merge(message))
    }

    pub fn abort_merge(&self) {
        dispatch!(self.abort_merge())
    }

    /// A file as it was in a commit.
    pub fn file_at(&self, commit: &str, file: &str) -> Result<Vec<u8>> {
        dispatch!(self.file_at(commit, file))
    }

    /// The name Git signs this person's changes with (`user.name`), if one
    /// is set. This is how a history tells "you" from the others.
    pub fn author(&self) -> Option<String> {
        dispatch!(self.author())
    }

    /// The changes waiting to be sent, newest first.
    pub fn unsent(&self) -> Result<Vec<Commit>> {
        dispatch!(self.unsent())
    }
}

/// When the repository at `root` last talked to its remote: both engines
/// write this file on every fetch.
fn last_exchange(root: &Path) -> Option<u64> {
    clock::written(&root.join(".git/FETCH_HEAD"))
}

/// "https://user:token@host/x" becomes "https://host/x".
pub(crate) fn without_credentials(url: &str) -> String {
    match url.split_once("://") {
        Some((scheme, rest)) => {
            let host_starts = rest.find('/').unwrap_or(rest.len());
            match rest[..host_starts].rfind('@') {
                Some(at) => format!("{scheme}://{}", &rest[at + 1..]),
                None => url.to_string(),
            }
        }
        None => url.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hides_credentials_in_a_remote_address() {
        assert_eq!(
            without_credentials("https://me:token@example.com/a/b.git"),
            "https://example.com/a/b.git"
        );
        assert_eq!(
            without_credentials("https://example.com/a/b.git"),
            "https://example.com/a/b.git"
        );
        assert_eq!(
            without_credentials("git@example.com:a/b.git"),
            "git@example.com:a/b.git"
        );
    }
}
