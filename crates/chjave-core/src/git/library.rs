//! Git in this process, with libgit2: what the iPhone uses, since it starts
//! no other program. The results are those of [`super::program`]: the
//! same commits, messages and history, read the same way.
//!
//! The remote is reached over SSH with a key the device made for itself,
//! or over HTTPS with a token. An SSH server is trusted the first time it
//! is met, then held to the identity it gave (as `ssh` does with
//! `known_hosts`); GitHub's identity is known in advance. HTTPS
//! certificates are checked by the system.

use std::cell::{Cell, RefCell};
use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::UNIX_EPOCH;

use data_encoding::BASE64_NOPAD;
use git2::build::{CheckoutBuilder, RepoBuilder};
use git2::{
    BranchType, CertificateCheckStatus, Cred, CredentialType, Delta, DiffFindOptions, ErrorClass,
    ErrorCode, FetchOptions, IndexAddOption, MergeOptions, Oid, PushOptions, RebaseOptions,
    RemoteCallbacks, RepositoryInitOptions, ResetType, Signature, Sort, StatusOptions,
};
use zeroize::Zeroizing;

use super::{Commit, Conflict, Side, SyncReport, SyncStatus, Version, without_credentials};
use crate::error::{Error, Result};

/// How this device proves who it is to the remotes: that of the store, and
/// those of its shared folders.
#[derive(Default)]
pub struct Access {
    /// The key the device made for itself, added to the remote as a
    /// deploy key.
    pub ssh: Option<SshKey>,
    /// A login and token, for an `https://` remote.
    pub https: Option<HttpsLogin>,
    /// The remotes with a login of their own. A shared folder needs one:
    /// GitHub takes a deploy key on one repository only.
    pub remotes: Vec<RemoteLogin>,
    /// The file that keeps the identities of the SSH servers met before.
    /// Without it, only the servers known in advance are accepted.
    pub known_hosts: Option<PathBuf>,
    /// Who signs the changes made here, when the repository does not say:
    /// the name and email of the person's OpenPGP key.
    pub author: Option<(String, String)>,
}

/// An SSH key pair in the OpenSSH formats.
pub struct SshKey {
    pub private: Zeroizing<String>,
    pub public: String,
}

pub struct HttpsLogin {
    pub username: String,
    pub token: Zeroizing<String>,
}

/// What is shown to the remote at `url`, and to no other.
pub struct RemoteLogin {
    /// As it is written in the repository.
    pub url: String,
    pub ssh: Option<SshKey>,
    pub https: Option<HttpsLogin>,
}

impl Access {
    /// The key and the token for the remote at `url`: its own if it has a
    /// login, even an empty one, else those of the store.
    fn login(&self, url: &str) -> (Option<&SshKey>, Option<&HttpsLogin>) {
        match self.remotes.iter().find(|remote| remote.url == url) {
            Some(own) => (own.ssh.as_ref(), own.https.as_ref()),
            None => (self.ssh.as_ref(), self.https.as_ref()),
        }
    }
}

impl fmt::Debug for Access {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Never the private key nor the token.
        formatter
            .debug_struct("Access")
            .field("ssh", &self.ssh.as_ref().map(|key| &key.public))
            .field("https", &self.https.as_ref().map(|login| &login.username))
            .field(
                "remotes",
                &self
                    .remotes
                    .iter()
                    .map(|remote| without_credentials(&remote.url))
                    .collect::<Vec<_>>(),
            )
            .field("known_hosts", &self.known_hosts)
            .field("author", &self.author)
            .finish()
    }
}

/// The identities of SSH servers known in advance, as `ssh-keygen -l`
/// writes them. GitHub publishes its own:
/// https://docs.github.com/en/authentication/keeping-your-account-and-data-secure/githubs-ssh-key-fingerprints
const KNOWN_SERVERS: &[(&str, &str)] = &[
    (
        "github.com",
        "SHA256:+DiY3wvvV6TuJJhbpZisF/zLDA0zPMSvHdkr4UvCOqU",
    ),
    (
        "github.com",
        "SHA256:p2QAMXNIC1TJYWeIOttrVc98/R1BUFWu3/LiyKgUfQM",
    ),
    (
        "github.com",
        "SHA256:uNiVztksCsDhcc0u9e8BujQXVUpKZIDTMczCvj3tD2s",
    ),
];

/// Who to sign with when neither the repository nor the access says.
const FALLBACK_AUTHOR: (&str, &str) = ("Chjave", "chjave@localhost");

#[derive(Debug, Clone)]
pub(super) struct Library {
    root: PathBuf,
    access: Arc<Access>,
}

/// What happened while talking to the remote, to name a failure exactly.
#[derive(Default)]
struct Exchange {
    /// The server whose identity was not the one known.
    changed_host: RefCell<Option<String>>,
    /// The remote refused every credential offered.
    refused: Cell<bool>,
    /// The remote refused an update of a branch, and why.
    rejected: RefCell<Option<String>>,
}

impl Library {
    pub(super) fn at(root: impl Into<PathBuf>, access: Arc<Access>) -> Self {
        Self {
            root: root.into(),
            access,
        }
    }

    pub(super) fn clone_from(
        url: &str,
        destination: impl Into<PathBuf>,
        access: Arc<Access>,
    ) -> Result<Self> {
        let library = Self::at(destination, access);
        if let Some(parent) = library.root.parent() {
            fs::create_dir_all(parent)?;
        }
        library.talk(url, |callbacks| {
            let mut options = FetchOptions::new();
            options.remote_callbacks(callbacks);
            RepoBuilder::new()
                .fetch_options(options)
                .clone(url, &library.root)
                .map(drop)
        })?;
        Ok(library)
    }

    pub fn settle_branch(&self) -> Result<bool> {
        let repository = self.open()?;
        if head_commit(&repository).is_some() {
            return Ok(true);
        }
        let branches: Vec<(String, Oid)> = repository
            .branches(Some(BranchType::Remote))
            .map_err(git)?
            .filter_map(|branch| {
                let (branch, _) = branch.ok()?;
                let name = branch.name().ok()??.to_string();
                let target = branch.get().target()?;
                let short = name.strip_prefix("origin/")?.to_string();
                (short != "HEAD").then_some((short, target))
            })
            .collect();
        let [(name, target)] = branches.as_slice() else {
            return Ok(false);
        };
        let commit = repository.find_commit(*target).map_err(git)?;
        let mut branch = repository.branch(name, &commit, false).map_err(git)?;
        branch
            .set_upstream(Some(&format!("origin/{name}")))
            .map_err(git)?;
        repository
            .set_head(&format!("refs/heads/{name}"))
            .map_err(git)?;
        repository
            .checkout_head(Some(CheckoutBuilder::new().force()))
            .map_err(git)?;
        Ok(head_commit(&repository).is_some())
    }

    pub fn exists(&self) -> bool {
        self.root.join(".git").exists()
    }

    pub fn version(&self) -> Result<String> {
        let (major, minor, revision) = git2::Version::get().libgit2_version();
        Ok(format!("libgit2 {major}.{minor}.{revision}"))
    }

    pub fn init(&self) -> Result<()> {
        if !self.exists() {
            git2::Repository::init_opts(
                &self.root,
                RepositoryInitOptions::new().initial_head("main"),
            )
            .map_err(git)?;
        }
        Ok(())
    }

    pub fn status(&self) -> Result<SyncStatus> {
        if !self.exists() {
            return Ok(SyncStatus::default());
        }
        let repository = self.open()?;
        let mut status = SyncStatus {
            is_repository: true,
            branch: branch_name(&repository),
            ..SyncStatus::default()
        };
        if let Some(upstream) = upstream(&repository) {
            status.upstream = Some(upstream.short.clone());
            if let (Some(local), Some(remote)) = (head_commit(&repository), upstream.target) {
                let (ahead, behind) = repository.graph_ahead_behind(local, remote).map_err(git)?;
                status.ahead = ahead as u32;
                status.behind = behind as u32;
            }
        }
        let mut options = StatusOptions::new();
        options
            .include_untracked(true)
            .recurse_untracked_dirs(false)
            .include_ignored(false);
        status.uncommitted = repository.statuses(Some(&mut options)).map_err(git)?.len() as u32;
        status.remote_url = remote_url(&repository);
        status.last_sync = self.last_sync();
        Ok(status)
    }

    pub fn forget(&self, folder: &str, paths: &[&Path], message: &str) -> Result<()> {
        let repository = self.open()?;
        let mut index = repository.index().map_err(git)?;
        index.remove_dir(Path::new(folder), 0).map_err(git)?;
        index.write().map_err(git)?;
        self.commit(paths, message)
    }

    pub fn connect(&self, url: &str) -> Result<()> {
        let repository = self.open()?;
        let branch = branch_name(&repository).unwrap_or_else(|| "main".to_string());
        let before = repository
            .find_remote("origin")
            .ok()
            .and_then(|remote| remote.url().ok().map(str::to_string));
        let _ = repository.remote_delete("origin");
        repository.remote("origin", url).map_err(git)?;
        let linked = (|| {
            self.fetch(&repository)?;
            let has_branch = repository
                .branches(Some(BranchType::Remote))
                .map_err(git)?
                .next()
                .is_some();
            if has_branch {
                return Err(Error::RemoteNotEmpty);
            }
            let mut config = repository.config().map_err(git)?;
            let merge = format!("refs/heads/{branch}");
            config
                .set_str(&format!("branch.{branch}.remote"), "origin")
                .map_err(git)?;
            config
                .set_str(&format!("branch.{branch}.merge"), &merge)
                .map_err(git)?;
            let tracked = Upstream {
                short: format!("origin/{branch}"),
                reference: format!("refs/remotes/origin/{branch}"),
                merge,
                target: None,
            };
            self.push(&repository, &tracked)?;
            self.fetch(&repository)
        })();
        if linked.is_err() {
            let _ = repository.remote_delete("origin");
            if let Some(before) = before {
                let _ = repository.remote("origin", &before);
            }
        }
        linked
    }

    pub fn configure(&self, name: &str, value: &str) -> Result<()> {
        self.open()?
            .config()
            .and_then(|mut config| config.set_str(name, value))
            .map_err(git)
    }

    pub fn commit(&self, paths: &[&Path], message: &str) -> Result<()> {
        if !self.exists() {
            return Ok(());
        }
        let repository = self.open()?;
        let mut index = repository.index().map_err(git)?;
        for path in paths {
            let relative = self.relative(path);
            let on_disk = self.root.join(&relative);
            if on_disk.is_dir() {
                index
                    .add_all([&relative], IndexAddOption::DEFAULT, None)
                    .map_err(git)?;
            } else if on_disk.exists() {
                index.add_path(&relative).map_err(git)?;
            } else {
                // Gone: removed from the index, if it was ever there, a file
                // or a folder. By its exact name: a pattern ("wifi?.gpg")
                // would take others with it.
                let _ = index.remove_path(&relative);
                let _ = index.remove_dir(&relative, 0);
            }
        }
        let parent = head_commit(&repository)
            .map(|id| repository.find_commit(id))
            .transpose()
            .map_err(git)?;
        let recorded = (|| {
            index.write().map_err(git)?;
            let tree = index.write_tree().map_err(git)?;
            let unchanged = match &parent {
                Some(parent) => parent.tree_id() == tree,
                None => index.is_empty(),
            };
            if unchanged {
                return Ok(());
            }
            let signature = self.signature(&repository)?;
            let tree = repository.find_tree(tree).map_err(git)?;
            let parents: Vec<&git2::Commit<'_>> = parent.iter().collect();
            repository
                .commit(
                    Some("HEAD"),
                    &signature,
                    &signature,
                    message,
                    &tree,
                    &parents,
                )
                .map_err(git)?;
            Ok(())
        })();
        recorded.inspect_err(|_| {
            // Nothing stays staged: the next change would take it along.
            let head = parent.as_ref().map(git2::Commit::as_object);
            let _ = repository.reset_default(head, paths.iter().map(|path| self.relative(path)));
        })
    }

    pub fn sync(&self) -> Result<SyncReport> {
        if !self.exists() {
            return Err(Error::NotARepository);
        }
        let repository = self.open()?;
        let Some(tracked) = upstream(&repository) else {
            return Err(Error::NoRemote);
        };
        self.fetch(&repository)?;
        let remote = repository.refname_to_id(&tracked.reference).ok();
        let local = head_commit(&repository);

        let received = match (remote, local) {
            (Some(remote), local) => commits(&repository, remote, local)?,
            (None, _) => Vec::new(),
        };
        if let (Some(remote), false) = (remote, received.is_empty()) {
            let ahead = match local {
                Some(local) => repository.graph_ahead_behind(local, remote).map_err(git)?.0,
                None => 0,
            };
            if ahead == 0 {
                fast_forward(&repository, remote)?;
            } else {
                self.rebase(&repository, remote)?;
            }
        }

        let sent = match head_commit(&repository) {
            Some(local) => commits(&repository, local, remote)?,
            None => Vec::new(),
        };
        if !sent.is_empty() {
            self.push(&repository, &tracked)?;
        }
        Ok(SyncReport { received, sent })
    }

    pub fn log(&self, limit: usize, path: Option<&Path>) -> Result<Vec<Commit>> {
        if !self.exists() {
            return Ok(Vec::new());
        }
        let repository = self.open()?;
        let Some(head) = head_commit(&repository) else {
            return Ok(Vec::new());
        };
        let mut walk = repository.revwalk().map_err(git)?;
        walk.push(head).map_err(git)?;
        walk.set_sorting(Sort::TOPOLOGICAL | Sort::TIME)
            .map_err(git)?;
        let follow = path.is_some_and(|path| path.extension().is_some_and(|ext| ext == "gpg"));
        let mut current = path.map(|path| self.relative(path));
        let mut found = Vec::new();
        for id in walk {
            if found.len() >= limit {
                break;
            }
            let commit = repository.find_commit(id.map_err(git)?).map_err(git)?;
            let Some(path) = current.clone() else {
                found.push(describe(&commit));
                continue;
            };
            if !touches(&commit, &path) {
                continue;
            }
            found.push(describe(&commit));
            if follow
                && entry(&commit, &path).is_some()
                && first_parent_lacks(&commit, &path)
                && let Some(old) = renamed_from(&repository, &commit, &path)
            {
                current = Some(old);
            }
        }
        Ok(found)
    }

    pub fn versions(&self, file: &Path) -> Result<Vec<Version>> {
        if !self.exists() {
            return Ok(Vec::new());
        }
        let repository = self.open()?;
        let Some(head) = head_commit(&repository) else {
            return Ok(Vec::new());
        };
        let mut walk = repository.revwalk().map_err(git)?;
        walk.push(head).map_err(git)?;
        walk.set_sorting(Sort::TOPOLOGICAL | Sort::TIME)
            .map_err(git)?;
        let mut current = self.relative(file);
        let mut versions = Vec::new();
        for id in walk {
            let commit = repository.find_commit(id.map_err(git)?).map_err(git)?;
            // A merge is compared with this machine's side only.
            let here = entry(&commit, &current);
            let before = commit
                .parent(0)
                .ok()
                .and_then(|parent| entry(&parent, &current));
            if here == before {
                continue;
            }
            if here.is_none() {
                // The change that deleted it: nothing to read.
                continue;
            }
            versions.push(Version {
                commit: describe(&commit),
                file: path_text(&current),
            });
            if before.is_none()
                && let Some(old) = renamed_from(&repository, &commit, &current)
            {
                current = old;
            }
        }
        Ok(versions)
    }

    pub fn touched(&self) -> Result<Vec<(Commit, Vec<String>)>> {
        let repository = self.open()?;
        let Some(head) = head_commit(&repository) else {
            return Ok(Vec::new());
        };
        let mut walk = repository.revwalk().map_err(git)?;
        walk.push(head).map_err(git)?;
        walk.set_sorting(Sort::TOPOLOGICAL | Sort::TIME)
            .map_err(git)?;
        let mut touched = Vec::new();
        for id in walk {
            let commit = repository.find_commit(id.map_err(git)?).map_err(git)?;
            if commit.parent_count() > 1 {
                continue;
            }
            let files = changed_files(&repository, &commit)?;
            touched.push((describe(&commit), files));
        }
        Ok(touched)
    }

    pub fn unshared(&self) -> Result<Vec<(Commit, Vec<String>)>> {
        let repository = self.open()?;
        let Some(head) = head_commit(&repository) else {
            return Ok(Vec::new());
        };
        let mut walk = repository.revwalk().map_err(git)?;
        walk.push(head).map_err(git)?;
        walk.set_sorting(Sort::TOPOLOGICAL | Sort::TIME)
            .map_err(git)?;
        let mut found = Vec::new();
        for id in walk {
            let commit = repository.find_commit(id.map_err(git)?).map_err(git)?;
            if commit.parent_count() > 1
                || !commit
                    .summary()
                    .ok()
                    .flatten()
                    .unwrap_or("")
                    .starts_with("Unshare ")
            {
                continue;
            }
            let paths = commit
                .body()
                .ok()
                .flatten()
                .unwrap_or_default()
                .lines()
                .filter_map(|line| line.trim().strip_prefix("Change "))
                .map(str::to_string)
                .collect();
            found.push((describe(&commit), paths));
        }
        Ok(found)
    }

    pub fn conflicts(&self) -> Result<Vec<Conflict>> {
        let repository = self.open()?;
        let tracked = upstream(&repository).ok_or(Error::NoRemote)?;
        let mine = head_commit(&repository).ok_or(Error::NoRemote)?;
        let theirs = tracked.target.ok_or(Error::NoRemote)?;
        let base = repository.merge_base(mine, theirs).map_err(git)?;
        let tree = |id: Oid| repository.find_commit(id).and_then(|commit| commit.tree());
        let changed = |tip: Oid| -> Result<Vec<String>> {
            let diff = repository
                .diff_tree_to_tree(
                    Some(&tree(base).map_err(git)?),
                    Some(&tree(tip).map_err(git)?),
                    None,
                )
                .map_err(git)?;
            Ok(diff
                .deltas()
                .filter_map(|delta| {
                    delta
                        .new_file()
                        .path()
                        .or_else(|| delta.old_file().path())
                        .map(path_text)
                })
                .collect())
        };
        let theirs_changed = changed(theirs)?;
        let blob = |tip: Oid, file: &str| {
            repository
                .find_commit(tip)
                .ok()
                .and_then(|commit| entry(&commit, Path::new(file)))
        };
        let side = |tip: Oid, file: &str, since: Option<Oid>| -> Result<Option<Side>> {
            if blob(tip, file).is_none() {
                return Ok(None);
            }
            let mut walk = repository.revwalk().map_err(git)?;
            walk.push(tip).map_err(git)?;
            if let Some(since) = since {
                walk.hide(since).map_err(git)?;
            }
            walk.set_sorting(Sort::TOPOLOGICAL | Sort::TIME)
                .map_err(git)?;
            for id in walk {
                let commit = repository.find_commit(id.map_err(git)?).map_err(git)?;
                if touches(&commit, Path::new(file)) {
                    return Ok(Some(Side {
                        tip: tip.to_string(),
                        last: describe(&commit),
                    }));
                }
            }
            Ok(None)
        };
        let mut conflicts = Vec::new();
        for file in changed(mine)? {
            if !theirs_changed.contains(&file) || blob(mine, &file) == blob(theirs, &file) {
                continue;
            }
            conflicts.push(Conflict {
                mine: side(mine, &file, Some(base))?,
                theirs: side(theirs, &file, Some(base))?,
                base: side(base, &file, None)?,
                file,
            });
        }
        Ok(conflicts)
    }

    pub fn begin_merge(&self) -> Result<()> {
        let repository = self.open()?;
        let tracked = upstream(&repository).ok_or(Error::NoRemote)?;
        let theirs = tracked.target.ok_or(Error::NoRemote)?;
        let annotated = repository.find_annotated_commit(theirs).map_err(git)?;
        repository
            .merge(
                &[&annotated],
                Some(&mut MergeOptions::new()),
                Some(CheckoutBuilder::new().allow_conflicts(true).safe()),
            )
            .map_err(git)
    }

    pub fn stage(&self, file: &Path, exists: bool) -> Result<()> {
        let repository = self.open()?;
        let mut index = repository.index().map_err(git)?;
        let relative = self.relative(file);
        let _ = index.conflict_remove(&relative);
        if exists {
            index.add_path(&relative).map_err(git)?;
        } else {
            let _ = index.remove_path(&relative);
            let on_disk = self.root.join(&relative);
            if on_disk.exists() {
                fs::remove_file(on_disk)?;
            }
        }
        index.write().map_err(git)
    }

    pub fn finish_merge(&self, message: &str) -> Result<()> {
        let mut repository = self.open()?;
        let mut theirs = Vec::new();
        repository
            .mergehead_foreach(|id| {
                theirs.push(*id);
                true
            })
            .map_err(git)?;
        let repository = repository;
        let mut index = repository.index().map_err(git)?;
        if index.has_conflicts() {
            self.abort_merge();
            return Err(Error::Conflict);
        }
        let tree = repository
            .find_tree(index.write_tree().map_err(git)?)
            .map_err(git)?;
        let mine = repository
            .find_commit(head_commit(&repository).ok_or(Error::NoRemote)?)
            .map_err(git)?;
        let theirs: Vec<git2::Commit<'_>> = theirs
            .into_iter()
            .map(|id| repository.find_commit(id))
            .collect::<std::result::Result<_, _>>()
            .map_err(git)?;
        let mut parents = vec![&mine];
        parents.extend(theirs.iter());
        let signature = self.signature(&repository)?;
        repository
            .commit(
                Some("HEAD"),
                &signature,
                &signature,
                message,
                &tree,
                &parents,
            )
            .map_err(git)?;
        repository.cleanup_state().map_err(git)
    }

    pub fn abort_merge(&self) {
        let Ok(repository) = self.open() else {
            return;
        };
        if let Some(head) = head_commit(&repository)
            && let Ok(commit) = repository.find_object(head, None)
        {
            let _ = repository.reset(&commit, ResetType::Hard, None);
        }
        let _ = repository.cleanup_state();
    }

    pub fn file_at(&self, commit: &str, file: &str) -> Result<Vec<u8>> {
        if commit.is_empty() || !commit.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(Error::Git {
                message: format!("not a commit: {commit}"),
            });
        }
        let repository = self.open()?;
        let id = Oid::from_str(commit).map_err(git)?;
        let commit = repository.find_commit(id).map_err(git)?;
        let entry = commit
            .tree()
            .map_err(git)?
            .get_path(Path::new(file))
            .map_err(git)?;
        let blob = repository.find_blob(entry.id()).map_err(git)?;
        Ok(blob.content().to_vec())
    }

    pub fn remote_url(&self) -> Option<String> {
        remote_url(&self.open().ok()?)
    }

    pub fn author(&self) -> Option<String> {
        let repository = self.open().ok()?;
        let name = repository.config().ok()?.get_string("user.name").ok()?;
        let name = name.trim().to_string();
        (!name.is_empty()).then_some(name)
    }

    pub fn unsent(&self) -> Result<Vec<Commit>> {
        let repository = self.open()?;
        let (Some(tracked), Some(local)) = (upstream(&repository), head_commit(&repository)) else {
            return Ok(Vec::new());
        };
        commits(&repository, local, tracked.target)
    }

    // ---------------------------------------------------------------- inside

    fn open(&self) -> Result<git2::Repository> {
        git2::Repository::open(&self.root).map_err(|error| match error.code() {
            ErrorCode::NotFound => Error::NotARepository,
            _ => git(error),
        })
    }

    /// `path` relative to the root of the store, as Git names files.
    fn relative(&self, path: &Path) -> PathBuf {
        path.strip_prefix(&self.root).unwrap_or(path).to_path_buf()
    }

    /// libgit2 writes `.git/FETCH_HEAD` on every fetch, as Git does.
    fn last_sync(&self) -> Option<u64> {
        let modified = fs::metadata(self.root.join(".git/FETCH_HEAD"))
            .ok()?
            .modified()
            .ok()?;
        Some(modified.duration_since(UNIX_EPOCH).ok()?.as_secs())
    }

    /// Who signs a change: the repository's `user.name` and `user.email`,
    /// else the person's key, else Chjave.
    fn signature(&self, repository: &git2::Repository) -> Result<Signature<'static>> {
        if let Ok(signature) = repository.signature() {
            return Ok(signature.to_owned());
        }
        let (name, email) = self
            .access
            .author
            .clone()
            .unwrap_or_else(|| (FALLBACK_AUTHOR.0.into(), FALLBACK_AUTHOR.1.into()));
        Signature::now(&name, &email).map_err(git)
    }

    fn fetch(&self, repository: &git2::Repository) -> Result<()> {
        let mut remote = repository
            .find_remote("origin")
            .map_err(|_| Error::NoRemote)?;
        let url = address_of(&remote);
        self.talk(&url, |callbacks| {
            let mut options = FetchOptions::new();
            options.remote_callbacks(callbacks);
            remote.fetch::<&str>(&[], Some(&mut options), None)
        })
    }

    fn push(&self, repository: &git2::Repository, tracked: &Upstream) -> Result<()> {
        let mut remote = repository
            .find_remote("origin")
            .map_err(|_| Error::NoRemote)?;
        let local = repository.head().map_err(git)?;
        let local = local.name().unwrap_or("HEAD").to_string();
        let refspec = format!("{local}:{}", tracked.merge);
        let exchange = Exchange::default();
        let url = address_of(&remote);
        let result = self.talk_with(&url, &exchange, |mut callbacks| {
            callbacks.push_update_reference(|reference, status| {
                if let Some(status) = status {
                    *exchange.rejected.borrow_mut() = Some(format!("{reference}: {status}"));
                }
                Ok(())
            });
            let mut options = PushOptions::new();
            options.remote_callbacks(callbacks);
            remote.push(&[refspec.as_str()], Some(&mut options))
        });
        result?;
        if let Some(reason) = exchange.rejected.borrow_mut().take() {
            return Err(Error::Git {
                message: format!("the remote refused the update: {reason}"),
            });
        }
        Ok(())
    }

    /// Replays this machine's commits on top of `onto`. Stops, leaving the
    /// store as it was, if they touch what the remote changed.
    fn rebase(&self, repository: &git2::Repository, onto: Oid) -> Result<()> {
        let upstream = repository.find_annotated_commit(onto).map_err(git)?;
        let mut options = RebaseOptions::new();
        let mut rebase = repository
            .rebase(None, Some(&upstream), None, Some(&mut options))
            .map_err(git)?;
        let committer = self.signature(repository)?;
        while let Some(operation) = rebase.next() {
            let stopped = operation.is_err()
                || repository
                    .index()
                    .map_or(true, |index| index.has_conflicts());
            if stopped {
                let _ = rebase.abort();
                return Err(Error::Conflict);
            }
            if let Err(error) = rebase.commit(None, &committer, None) {
                // A commit the remote already has is skipped, as Git does.
                if error.code() != ErrorCode::Applied {
                    let _ = rebase.abort();
                    return Err(git(error));
                }
            }
        }
        rebase.finish(Some(&committer)).map_err(git)
    }

    /// Runs `work` with callbacks that offer this device's credentials and
    /// check the server's identity; names the failure precisely.
    fn talk<T>(
        &self,
        url: &str,
        work: impl FnOnce(RemoteCallbacks<'_>) -> std::result::Result<T, git2::Error>,
    ) -> Result<T> {
        let exchange = Exchange::default();
        self.talk_with(url, &exchange, work)
    }

    fn talk_with<'a, T>(
        &'a self,
        url: &str,
        exchange: &'a Exchange,
        work: impl FnOnce(RemoteCallbacks<'a>) -> std::result::Result<T, git2::Error>,
    ) -> Result<T> {
        let mut callbacks = RemoteCallbacks::new();
        let access = &self.access;
        let (ssh, https) = access.login(url);
        let expected = web_server(url);
        let mut attempts = 0;
        callbacks.credentials(move |asked, username, allowed| {
            attempts += 1;
            // libgit2 asks again after each refusal: after a few, the
            // remote has said no.
            if attempts > 3 {
                exchange.refused.set(true);
                return Err(git2::Error::from_str("the remote refused the credentials"));
            }
            let username = username.unwrap_or("git");
            if allowed.contains(CredentialType::SSH_KEY)
                && let Some(key) = ssh
            {
                return Cred::ssh_key_from_memory(username, Some(&key.public), &key.private, None);
            }
            if allowed.contains(CredentialType::USER_PASS_PLAINTEXT)
                && let Some(login) = https
                // A server may send us to another one: the token was not
                // given for that one.
                && web_server(asked) == expected
            {
                return Cred::userpass_plaintext(&login.username, &login.token);
            }
            if allowed.contains(CredentialType::USERNAME) {
                return Cred::username(username);
            }
            exchange.refused.set(true);
            Err(git2::Error::from_str("no key or token for this remote"))
        });
        let known_hosts = access.known_hosts.clone();
        callbacks.certificate_check(move |certificate, host| {
            let Some(host_key) = certificate.as_hostkey() else {
                // An HTTPS certificate, already checked by the system.
                return Ok(CertificateCheckStatus::CertificatePassthrough);
            };
            let Some(hash) = host_key.hash_sha256() else {
                return Err(git2::Error::from_str("the server gave no SHA-256 identity"));
            };
            let fingerprint = format!("SHA256:{}", BASE64_NOPAD.encode(hash));
            match trust(host, &fingerprint, known_hosts.as_deref()) {
                Trust::Known => Ok(CertificateCheckStatus::CertificateOk),
                Trust::New => {
                    if let Some(file) = &known_hosts {
                        remember(file, host, &fingerprint);
                    }
                    Ok(CertificateCheckStatus::CertificateOk)
                }
                Trust::Changed => {
                    *exchange.changed_host.borrow_mut() = Some(host.to_string());
                    Err(git2::Error::from_str("the identity of the server changed"))
                }
            }
        });
        work(callbacks).map_err(|error| {
            if let Some(host) = exchange.changed_host.borrow_mut().take() {
                return Error::HostKeyChanged { host };
            }
            if exchange.refused.get() || error.code() == ErrorCode::Auth {
                return Error::AccessDenied {
                    detail: error.message().to_string(),
                };
            }
            network(error)
        })
    }
}

/// The address of a remote, as it is written in the repository.
fn address_of(remote: &git2::Remote<'_>) -> String {
    remote.url().unwrap_or_default().to_string()
}

/// The server of an `https://` address, to compare two of them:
/// "git.example.com:8443".
fn web_server(url: &str) -> Option<String> {
    let url = without_credentials(url);
    let rest = url.strip_prefix("https://")?;
    let server = rest.split('/').next()?.to_ascii_lowercase();
    Some(server.strip_suffix(":443").unwrap_or(&server).to_string())
}

/// The branch a local one follows.
struct Upstream {
    /// "origin/main", as Git shows it.
    short: String,
    /// "refs/remotes/origin/main".
    reference: String,
    /// "refs/heads/main": the branch's name on the remote.
    merge: String,
    /// Where it was at the last fetch, if it was ever fetched.
    target: Option<Oid>,
}

fn upstream(repository: &git2::Repository) -> Option<Upstream> {
    let head = repository.find_reference("HEAD").ok()?;
    let local = head.symbolic_target().ok()??.to_string();
    let reference = repository.branch_upstream_name(&local).ok()?;
    let reference = reference.as_str().ok()?.to_string();
    let merge = repository.branch_upstream_merge(&local).ok()?;
    Some(Upstream {
        short: reference
            .strip_prefix("refs/remotes/")
            .unwrap_or(&reference)
            .to_string(),
        target: repository.refname_to_id(&reference).ok(),
        merge: merge.as_str().ok()?.to_string(),
        reference,
    })
}

fn remote_url(repository: &git2::Repository) -> Option<String> {
    let remote = repository.find_remote("origin").ok()?;
    remote.url().ok().map(without_credentials)
}

/// "main", even before the first commit.
fn branch_name(repository: &git2::Repository) -> Option<String> {
    let head = repository.find_reference("HEAD").ok()?;
    match head.symbolic_target().ok().flatten() {
        Some(target) => target.strip_prefix("refs/heads/").map(str::to_string),
        None => Some("(detached)".to_string()),
    }
}

fn head_commit(repository: &git2::Repository) -> Option<Oid> {
    repository
        .head()
        .ok()?
        .peel_to_commit()
        .ok()
        .map(|commit| commit.id())
}

/// The commits reachable from `from` and not from `not`, newest first.
fn commits(repository: &git2::Repository, from: Oid, not: Option<Oid>) -> Result<Vec<Commit>> {
    let mut walk = repository.revwalk().map_err(git)?;
    walk.push(from).map_err(git)?;
    if let Some(not) = not {
        walk.hide(not).map_err(git)?;
    }
    walk.set_sorting(Sort::TOPOLOGICAL | Sort::TIME)
        .map_err(git)?;
    walk.map(|id| {
        let commit = repository.find_commit(id.map_err(git)?).map_err(git)?;
        Ok(describe(&commit))
    })
    .collect()
}

fn fast_forward(repository: &git2::Repository, to: Oid) -> Result<()> {
    let target = repository.find_object(to, None).map_err(git)?;
    repository
        .checkout_tree(&target, Some(CheckoutBuilder::new().safe()))
        .map_err(git)?;
    let mut head = repository.head().map_err(git)?;
    head.set_target(to, "Chjave: fast-forward").map_err(git)?;
    Ok(())
}

fn describe(commit: &git2::Commit<'_>) -> Commit {
    Commit {
        id: commit.id().to_string(),
        author: String::from_utf8_lossy(commit.author().name_bytes()).into_owned(),
        date: commit.time().seconds().max(0) as u64,
        message: commit
            .summary()
            .ok()
            .flatten()
            .unwrap_or_default()
            .to_string(),
    }
}

/// The id of `path` in a commit, if it is there.
fn entry(commit: &git2::Commit<'_>, path: &Path) -> Option<Oid> {
    commit
        .tree()
        .ok()?
        .get_path(path)
        .ok()
        .map(|entry| entry.id())
}

/// Whether a commit changed `path`. A merge changed it only if it differs
/// from every side, as `git log -- path` reads history.
fn touches(commit: &git2::Commit<'_>, path: &Path) -> bool {
    let here = entry(commit, path);
    if commit.parent_count() == 0 {
        return here.is_some();
    }
    commit.parents().all(|parent| entry(&parent, path) != here)
}

fn first_parent_lacks(commit: &git2::Commit<'_>, path: &Path) -> bool {
    commit
        .parent(0)
        .ok()
        .is_none_or(|parent| entry(&parent, path).is_none())
}

/// The name `path` had before `commit`, if the commit renamed it.
fn renamed_from(
    repository: &git2::Repository,
    commit: &git2::Commit<'_>,
    path: &Path,
) -> Option<PathBuf> {
    let parent = commit.parent(0).ok()?;
    let mut diff = repository
        .diff_tree_to_tree(Some(&parent.tree().ok()?), Some(&commit.tree().ok()?), None)
        .ok()?;
    diff.find_similar(Some(DiffFindOptions::new().renames(true)))
        .ok()?;
    diff.deltas()
        .find(|delta| delta.status() == Delta::Renamed && delta.new_file().path() == Some(path))
        .and_then(|delta| delta.old_file().path().map(Path::to_path_buf))
}

/// The files a commit changed against its parent.
fn changed_files(repository: &git2::Repository, commit: &git2::Commit<'_>) -> Result<Vec<String>> {
    let parent_tree = commit.parent(0).ok().and_then(|parent| parent.tree().ok());
    let tree = commit.tree().map_err(git)?;
    let diff = repository
        .diff_tree_to_tree(parent_tree.as_ref(), Some(&tree), None)
        .map_err(git)?;
    Ok(diff
        .deltas()
        .filter_map(|delta| {
            delta
                .new_file()
                .path()
                .or_else(|| delta.old_file().path())
                .map(path_text)
        })
        .collect())
}

fn path_text(path: impl AsRef<Path>) -> String {
    path.as_ref().to_string_lossy().into_owned()
}

enum Trust {
    Known,
    New,
    Changed,
}

/// Whether `host` showed the identity known for it.
fn trust(host: &str, fingerprint: &str, known_hosts: Option<&Path>) -> Trust {
    let mut known: Vec<String> = KNOWN_SERVERS
        .iter()
        .filter(|(name, _)| *name == host)
        .map(|(_, fingerprint)| (*fingerprint).to_string())
        .collect();
    let pinned = !known.is_empty();
    if !pinned && let Some(file) = known_hosts {
        known.extend(
            fs::read_to_string(file)
                .unwrap_or_default()
                .lines()
                .filter_map(|line| line.split_once(' '))
                .filter(|(name, _)| *name == host)
                .map(|(_, fingerprint)| fingerprint.trim().to_string()),
        );
    }
    if known.iter().any(|known| known == fingerprint) {
        Trust::Known
    } else if known.is_empty() && known_hosts.is_some() {
        Trust::New
    } else {
        Trust::Changed
    }
}

/// Writes down a server met for the first time.
fn remember(file: &Path, host: &str, fingerprint: &str) {
    if let Some(folder) = file.parent() {
        let _ = fs::create_dir_all(folder);
    }
    if let Ok(mut handle) = OpenOptions::new().create(true).append(true).open(file) {
        let _ = writeln!(handle, "{host} {fingerprint}");
    }
}

fn git(error: git2::Error) -> Error {
    Error::Git {
        message: error.message().to_string(),
    }
}

/// A failure to reach the remote becomes `Offline`.
fn network(error: git2::Error) -> Error {
    const UNREACHABLE: &[&str] = &[
        "failed to resolve",
        "could not resolve",
        "timed out",
        "network is unreachable",
        "network is down",
        "no route to host",
        "connection refused",
        "failed to connect",
        "internet connection appears to be offline",
    ];
    let message = error.message().to_lowercase();
    let reachable_class = matches!(
        error.class(),
        ErrorClass::Net | ErrorClass::Ssh | ErrorClass::Os | ErrorClass::Http | ErrorClass::Ssl
    );
    if reachable_class && UNREACHABLE.iter().any(|sign| message.contains(sign)) {
        return Error::Offline;
    }
    git(error)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn holds_github_to_its_published_identity() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("known_hosts");
        let github = "SHA256:+DiY3wvvV6TuJJhbpZisF/zLDA0zPMSvHdkr4UvCOqU";
        assert!(matches!(
            trust("github.com", github, Some(&file)),
            Trust::Known
        ));
        assert!(matches!(
            trust("github.com", "SHA256:someoneelse", Some(&file)),
            Trust::Changed
        ));
        // Another server is trusted the first time, then held to it.
        assert!(matches!(
            trust("git.example.com", "SHA256:a", Some(&file)),
            Trust::New
        ));
        remember(&file, "git.example.com", "SHA256:a");
        assert!(matches!(
            trust("git.example.com", "SHA256:a", Some(&file)),
            Trust::Known
        ));
        assert!(matches!(
            trust("git.example.com", "SHA256:b", Some(&file)),
            Trust::Changed
        ));
        // Without a file to remember in, only the servers known in advance.
        assert!(matches!(
            trust("git.example.com", "SHA256:a", None),
            Trust::Changed
        ));
    }

    #[test]
    fn what_could_not_be_recorded_does_not_go_with_the_next_change() {
        let folder = tempfile::tempdir().unwrap();
        let repository = Library::at(folder.path(), Arc::new(Access::default()));
        repository.init().unwrap();
        let [first, second] = ["first.gpg", "second.gpg"].map(|name| folder.path().join(name));
        for file in [&first, &second] {
            fs::write(file, "x").unwrap();
        }
        // Another program holds the branch: nothing can be added to it.
        let lock = folder.path().join(".git/refs/heads/main.lock");
        fs::write(&lock, "").unwrap();
        assert!(repository.commit(&[&first], "Add first").is_err());

        fs::remove_file(&lock).unwrap();
        repository.commit(&[&second], "Add second").unwrap();
        assert_eq!(repository.log(5, Some(Path::new("first.gpg"))).unwrap(), []);
    }

    #[test]
    fn each_remote_gets_its_own_login() {
        let key = |name: &str| SshKey {
            private: Zeroizing::new(name.into()),
            public: name.into(),
        };
        let access = Access {
            ssh: Some(key("store")),
            https: Some(HttpsLogin {
                username: "me".into(),
                token: Zeroizing::new("TOKEN".into()),
            }),
            remotes: vec![
                RemoteLogin {
                    url: "git@github.com:acme/pass.git".into(),
                    ssh: Some(key("acme")),
                    https: None,
                },
                RemoteLogin {
                    url: "https://git.example.com/public.git".into(),
                    ssh: None,
                    https: None,
                },
            ],
            ..Access::default()
        };
        let shown = |url: &str| access.login(url).0.map(|key| key.public.as_str());
        assert_eq!(shown("git@github.com:me/pass.git"), Some("store"));
        assert_eq!(shown("git@github.com:acme/pass.git"), Some("acme"));
        // One without a login gets nothing: not the token of the store.
        let (ssh, https) = access.login("https://git.example.com/public.git");
        assert!(ssh.is_none() && https.is_none());
    }

    #[test]
    fn a_token_stays_with_its_server() {
        let server = |url| web_server(url).unwrap();
        assert_eq!(
            server("https://Git.example.com:443/a.git"),
            "git.example.com"
        );
        assert_eq!(server("https://me@git.example.com/a"), "git.example.com");
        assert_ne!(
            server("https://git.example.com:8443/a"),
            server("https://git.example.com/a")
        );
        assert!(web_server("git@example.com:a.git").is_none());
        assert!(web_server("http://example.com/a.git").is_none());
    }

    #[test]
    fn never_shows_a_secret_in_logs() {
        let access = Access {
            ssh: Some(SshKey {
                private: Zeroizing::new("PRIVATE".into()),
                public: "ssh-ed25519 AAAA".into(),
            }),
            https: Some(HttpsLogin {
                username: "me".into(),
                token: Zeroizing::new("TOKEN".into()),
            }),
            ..Access::default()
        };
        let shown = format!("{access:?}");
        assert!(!shown.contains("PRIVATE") && !shown.contains("TOKEN"));
        assert!(shown.contains("ssh-ed25519 AAAA"));
    }
}
