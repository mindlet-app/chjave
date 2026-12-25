//! What a store uses to encrypt its entries and to keep their history.
//!
//! On the Mac and in the command line: the `gpg` and `git` programs, the
//! ones `pass` uses ([`Backend::programs`]). On the iPhone, which starts no
//! other program: OpenPGP and Git in this process (`Backend::native`).

use std::path::Path;
use std::sync::Arc;

use crate::crypto::{Crypto, GnuPg};
use crate::error::Result;
use crate::git::Repository;

#[derive(Debug, Clone)]
pub struct Backend {
    pub crypto: Arc<dyn Crypto>,
    pub git: GitEngine,
}

/// Who works on the Git repository of a store.
#[derive(Debug, Clone, Default)]
pub enum GitEngine {
    /// The `git` program.
    #[default]
    Program,
    /// libgit2, in this process, reaching the remote with this access.
    #[cfg(feature = "native")]
    Library(Arc<crate::git::Access>),
}

impl Backend {
    /// GnuPG and Git, as programs.
    pub fn programs() -> Self {
        Self {
            crypto: Arc::new(GnuPg),
            git: GitEngine::Program,
        }
    }

    /// `crypto` (an OpenPGP keyring) and libgit2, in this process.
    #[cfg(feature = "native")]
    pub fn native(crypto: Arc<dyn Crypto>, access: Arc<crate::git::Access>) -> Self {
        Self {
            crypto,
            git: GitEngine::Library(access),
        }
    }

    /// How many repositories may talk to their remotes at the same time.
    /// Not all of them: a server refuses a crowd at its door (ten, for
    /// OpenSSH). And one by one in this process, where they share the file
    /// of the servers they know, and write in it.
    pub(crate) fn exchanges_at_once(&self) -> usize {
        match &self.git {
            GitEngine::Program => 8,
            #[cfg(feature = "native")]
            GitEngine::Library(_) => 1,
        }
    }

    /// The repository at `root`, worked on by this backend's Git.
    pub fn repository(&self, root: &Path) -> Result<Repository> {
        match &self.git {
            GitEngine::Program => Repository::at(root),
            #[cfg(feature = "native")]
            GitEngine::Library(access) => Ok(Repository::library(root, Arc::clone(access))),
        }
    }
}

impl Backend {
    /// Copies the repository at `url` into `destination`.
    pub fn clone_repository(&self, url: &str, destination: &Path) -> Result<Repository> {
        match &self.git {
            GitEngine::Program => Repository::clone_from(url, destination),
            #[cfg(feature = "native")]
            GitEngine::Library(access) => {
                Repository::clone_with(url, destination, Arc::clone(access))
            }
        }
    }
}

impl Default for Backend {
    fn default() -> Self {
        Self::programs()
    }
}
