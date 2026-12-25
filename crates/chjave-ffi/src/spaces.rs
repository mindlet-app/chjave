//! The spaces of the store: folders shared through their own repository.
//! See `chjave_core::space`, `chjave_core::share` and `chjave_core::github`.

use chjave_core::github::{self, GitHub};
use chjave_core::{share, space};

use crate::{Commit, KeyInfo, Result, SyncReport, SyncStatus, Vault, VaultError};

/// A folder with its own repository, or the store itself.
#[derive(uniffi::Record)]
pub struct Space {
    /// "" for the store itself, the first of the list.
    pub folder: String,
    pub status: SyncStatus,
}

/// What a sync did for one space.
#[derive(uniffi::Record)]
pub struct SpaceSync {
    pub folder: String,
    pub report: Option<SyncReport>,
    pub failure: Option<VaultError>,
}

/// A public key someone left in a space, to check with them before it is
/// used: give `data` to `Vault::add_person`.
#[derive(uniffi::Record)]
pub struct KeyOffer {
    pub key: KeyInfo,
    pub data: Vec<u8>,
}

/// The keys a space holds that ask for something.
#[derive(uniffi::Record)]
pub struct SpaceKeys {
    /// People who joined and cannot read yet.
    pub requests: Vec<KeyOffer>,
    /// People who can read, and whose key this Mac does not have yet:
    /// nothing can be written before it does.
    pub to_check: Vec<KeyOffer>,
    /// Your key, when you are one of those who ask: what to read aloud.
    pub yours_waiting: Option<KeyInfo>,
}

#[uniffi::export]
impl Vault {
    /// The store, then its spaces, by name. No network.
    pub fn spaces(&self) -> Result<Vec<Space>> {
        Ok(self
            .store
            .space_statuses()?
            .into_iter()
            .map(|(folder, status)| Space {
                folder,
                status: status.into(),
            })
            .collect())
    }

    /// Reads the sync state of the store itself. No network.
    pub fn sync_status(&self) -> Result<SyncStatus> {
        Ok(self.store.repository()?.status()?.into())
    }

    /// Exchanges every space with its remote. One that fails does not stop
    /// the others.
    pub fn sync_spaces(&self) -> Result<Vec<SpaceSync>> {
        let results = self.store.sync()?;
        let received = space::received(&results);
        if !received.is_empty() {
            self.remember(|usage| usage.follow(&received, |path| self.store.contains(path)));
        }
        Ok(results
            .into_iter()
            .map(|(folder, result)| {
                let (report, failure) = match result {
                    Ok(report) => (Some(report), None),
                    Err(error) => (None, Some(error.into())),
                };
                let commits = |commits: Vec<chjave_core::git::Commit>| {
                    commits
                        .into_iter()
                        .map(|commit| Commit::of(&folder, commit))
                        .collect()
                };
                SpaceSync {
                    report: report.map(|report| SyncReport {
                        received: commits(report.received),
                        sent: commits(report.sent),
                    }),
                    failure,
                    folder: folder.clone(),
                }
            })
            .collect())
    }

    /// The same as one answer: everything received and sent, or the first
    /// failure once every space had its turn.
    pub fn sync(&self) -> Result<SyncReport> {
        let results = self.sync_spaces()?;
        if results.is_empty() {
            return Err(match self.store.repository()?.exists() {
                true => VaultError::NoRemote,
                false => VaultError::NotARepository,
            });
        }
        let mut whole = SyncReport {
            received: Vec::new(),
            sent: Vec::new(),
        };
        for result in results {
            if let Some(failure) = result.failure {
                return Err(failure);
            }
            if let Some(report) = result.report {
                whole.received.extend(report.received);
                whole.sent.extend(report.sent);
            }
        }
        Ok(whole)
    }

    /// Gives `folder` its own repository, so that it can be shared without
    /// the rest. Nothing leaves this Mac yet.
    pub fn create_space(&self, folder: String) -> Result<()> {
        Ok(share::open_space(&self.store, &*self.keys()?, &folder)?)
    }

    /// Links a space to an empty repository, and sends it there.
    pub fn connect_space(&self, folder: String, url: String) -> Result<()> {
        Ok(self.store.connect_space(&folder, url.trim())?)
    }

    /// Creates the private repository "owner/name" on GitHub, links the
    /// space to it and sends it. Can be asked again if it stopped halfway.
    pub fn publish_space(&self, folder: String, owner: String, name: String) -> Result<()> {
        let github = GitHub::find().ok_or_else(no_gh)?;
        let address = github.prepare_private(&owner, &name)?;
        Ok(self.store.connect_space(&folder, &address)?)
    }

    /// Brings a shared folder under the name `folder`, and leaves your key
    /// in it. Send it with `sync_spaces`: that is how you ask to read.
    pub fn join_space(&self, url: String, folder: String) -> Result<()> {
        let keys = self.keys()?;
        Ok(share::join_space(&self.store, &*keys, url.trim(), &folder)?)
    }

    /// The shared folders of this store that are on another device of the
    /// person and not here: names to offer when joining one.
    pub fn absent_spaces(&self) -> Result<Vec<String>> {
        Ok(self.store.absent_spaces()?)
    }

    /// Takes a space off this device, once its remote answered that it has
    /// everything.
    pub fn leave_space(&self, folder: String) -> Result<()> {
        self.store.leave_space(&folder)?;
        Ok(())
    }

    /// The same without asking the remote. What only this device had is lost.
    pub fn drop_space(&self, folder: String) -> Result<()> {
        self.store.drop_space(&folder)?;
        Ok(())
    }

    /// Who asks to read `folder`, and whose key is still to be checked.
    pub fn space_keys(&self, folder: String) -> Result<SpaceKeys> {
        let door = share::door(&self.store, &self.keys()?.into(), &folder)?;
        let offers = |requests: Vec<share::Request>| -> Vec<KeyOffer> {
            requests
                .into_iter()
                .map(|request| KeyOffer {
                    key: request.key.into(),
                    data: request.data,
                })
                .collect()
        };
        Ok(SpaceKeys {
            requests: offers(door.requests),
            to_check: offers(door.to_check),
            yours_waiting: door.yours_waiting.map(KeyInfo::from),
        })
    }
}

/// What the `gh` program can do here.
#[derive(uniffi::Record)]
pub struct GitHubState {
    pub is_installed: bool,
    /// The login it is signed in with.
    pub account: Option<String>,
    /// Where a repository can be created: the account, then its
    /// organizations.
    pub owners: Vec<String>,
}

#[derive(uniffi::Record)]
pub struct GitHubInvitation {
    pub id: u64,
    /// "owner/name".
    pub repository: String,
    /// The login of who sent it.
    pub from: String,
    /// Chjave made the repository, as far as one can tell from outside.
    pub is_space: bool,
}

/// Someone who can reach the repository of a space.
#[derive(uniffi::Record)]
pub struct GitHubMember {
    pub login: String,
    /// Invited, and has not answered yet.
    pub is_pending: bool,
}

fn no_gh() -> VaultError {
    VaultError::GitHub {
        message: "gh is not installed".to_string(),
    }
}

fn github() -> Result<GitHub> {
    GitHub::find().ok_or_else(no_gh)
}

/// Asks GitHub who is signed in. Uses the network.
#[uniffi::export]
pub fn github_state() -> Result<GitHubState> {
    let Some(github) = GitHub::find() else {
        return Ok(GitHubState {
            is_installed: false,
            account: None,
            owners: Vec::new(),
        });
    };
    let owners = github.owners()?;
    Ok(GitHubState {
        is_installed: true,
        account: owners.first().cloned(),
        owners,
    })
}

/// The name to propose for the space at `url`: "clients" for
/// "https://github.com/aurore/pass-clients.git". May be empty, or one a
/// folder cannot have: see `is_valid_name`.
#[uniffi::export]
pub fn suggested_space_name(url: String) -> String {
    space::suggested_name(&url).to_string()
}

/// "owner/name" when `url` is the address of a repository on GitHub.
#[uniffi::export]
pub fn github_repository(url: String) -> Option<String> {
    github::repository_of(&url)
}

#[uniffi::export]
pub fn github_members(repository: String) -> Result<Vec<GitHubMember>> {
    Ok(github()?
        .members(&repository)?
        .into_iter()
        .map(|member| GitHubMember {
            login: member.login,
            is_pending: member.is_pending,
        })
        .collect())
}

/// Lets `login` reach the repository of a space: they see its names. What
/// they can read is decided by the keys.
#[uniffi::export]
pub fn github_invite(repository: String, login: String) -> Result<()> {
    Ok(github()?.invite(&repository, &login)?)
}

#[uniffi::export]
pub fn github_remove(repository: String, login: String) -> Result<()> {
    Ok(github()?.remove(&repository, &login)?)
}

/// The invitations waiting for the signed-in account.
#[uniffi::export]
pub fn github_invitations() -> Result<Vec<GitHubInvitation>> {
    Ok(github()?
        .invitations()?
        .into_iter()
        .map(|invitation| GitHubInvitation {
            id: invitation.id,
            repository: invitation.repository,
            from: invitation.from,
            is_space: invitation.is_space,
        })
        .collect())
}

/// Accepts an invitation. Returns the address of the repository.
#[uniffi::export]
pub fn github_accept(id: u64, repository: String) -> Result<String> {
    let github = github()?;
    github.accept(id)?;
    Ok(github.address(&repository)?)
}
