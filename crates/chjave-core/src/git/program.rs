//! Git as a program: what the Mac and the command line use, exactly the
//! `git` a person runs in a terminal.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::UNIX_EPOCH;

use super::{Commit, Conflict, Side, SyncReport, SyncStatus, Version, without_credentials};
use crate::error::{Error, Result};
use crate::github;
use crate::gpg::find_program;

const USUAL_FOLDERS: &[&str] = &["/usr/bin", "/opt/homebrew/bin", "/usr/local/bin"];

/// The `git` program, working in the repository of a store.
#[derive(Debug, Clone)]
pub struct Program {
    root: PathBuf,
    program: PathBuf,
}

impl Program {
    /// The repository at `root`. Fails if Git is not installed.
    pub(super) fn at(root: impl Into<PathBuf>) -> Result<Self> {
        let program = find_program(&["git"], USUAL_FOLDERS).ok_or(Error::GitMissing)?;
        Ok(Self {
            root: root.into(),
            program,
        })
    }

    /// Copies the repository at `url` into `destination`, which must not
    /// exist yet or be empty. This is how a store arrives on a new machine.
    pub(super) fn clone_from(url: &str, destination: impl Into<PathBuf>) -> Result<Self> {
        let repository = Self::at(destination)?;
        if let Some(parent) = repository.root.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut command = Command::new(&repository.program);
        repository.prepare(&mut command);
        // "--" ends the options: an address can never be read as one.
        command.args(["clone", "--quiet"]);
        if let Some((setting, value)) = github::sign_in_for(url) {
            command.arg("--config").arg(format!("{setting}={value}"));
        }
        command.args(["--", url]);
        command.arg(&repository.root);
        check_network(command.output()?)?;
        Ok(repository)
    }

    /// Puts the files of a fresh clone in place when Git left the folder
    /// empty. That happens when the remote names a default branch it does
    /// not have: a bare repository made as "master" and only ever pushed to
    /// as "main". With exactly one branch on the remote there is no doubt
    /// about which one is meant. Returns whether a commit is checked out.
    pub fn settle_branch(&self) -> Result<bool> {
        let has_commit = |repository: &Self| -> Result<bool> {
            let head = repository.run(&["rev-parse", "--verify", "--quiet", "HEAD"])?;
            Ok(head.status.success())
        };
        if has_commit(self)? {
            return Ok(true);
        }
        let listed = check(self.run(&[
            "for-each-ref",
            "--format=%(refname:lstrip=3)",
            "refs/remotes/origin",
        ])?)?;
        let names = String::from_utf8_lossy(&listed.stdout).into_owned();
        let branches: Vec<&str> = names.lines().filter(|name| *name != "HEAD").collect();
        let [branch] = branches.as_slice() else {
            return Ok(false);
        };
        let remote = format!("origin/{branch}");
        check(self.run(&["checkout", "--quiet", "-b", branch, "--track", &remote])?)?;
        has_commit(self)
    }

    pub fn exists(&self) -> bool {
        self.root.join(".git").exists()
    }

    /// "2.47.1", for diagnostics.
    pub fn version(&self) -> Result<String> {
        let output = Command::new(&self.program).arg("--version").output()?;
        Ok(parse_version(&String::from_utf8_lossy(&output.stdout)))
    }

    /// Turns the store into a repository.
    pub fn init(&self) -> Result<()> {
        if !self.exists() {
            check(self.run(&["init", "--quiet", "--initial-branch=main"])?)?;
        }
        Ok(())
    }

    /// Reads the state of the repository. No network.
    pub fn status(&self) -> Result<SyncStatus> {
        if !self.exists() {
            return Ok(SyncStatus::default());
        }
        let output = self.run(&["status", "--porcelain=v2", "--branch"])?;
        let mut status = SyncStatus {
            is_repository: true,
            ..SyncStatus::default()
        };
        for line in String::from_utf8_lossy(&output.stdout).lines() {
            if let Some(branch) = line.strip_prefix("# branch.head ") {
                status.branch = Some(branch.to_string());
            } else if let Some(upstream) = line.strip_prefix("# branch.upstream ") {
                status.upstream = Some(upstream.to_string());
            } else if let Some(counts) = line.strip_prefix("# branch.ab ") {
                // "+2 -1": two ahead, one behind.
                let mut counts = counts.split(' ');
                status.ahead = number(counts.next(), '+');
                status.behind = number(counts.next(), '-');
            } else if !line.starts_with('#') {
                status.uncommitted += 1;
            }
        }
        status.remote_url = self.remote_url();
        status.last_sync = self.last_sync();
        Ok(status)
    }

    /// Records a change: stages `paths` (added, changed or removed) and
    /// commits them. Does nothing if the store is not a repository. If it
    /// fails, nothing stays staged: the next change would take it along.
    pub fn commit(&self, paths: &[&Path], message: &str) -> Result<()> {
        if !self.exists() {
            return Ok(());
        }
        let mut add = self.command();
        add.args(["add", "--all", "--"]).args(paths);
        check(add.output()?)
            .and_then(|_| self.commit_staged(message))
            .inspect_err(|_| {
                let mut reset = self.command();
                reset.args(["reset", "--quiet", "--"]).args(paths);
                let _ = reset.output();
            })
    }

    /// Stops following `folder`, whose files stay on disk.
    pub fn forget(&self, folder: &str, paths: &[&Path], message: &str) -> Result<()> {
        check(self.run(&[
            "rm",
            "-r",
            "--cached",
            "--quiet",
            "--ignore-unmatch",
            "--",
            folder,
        ])?)?;
        let recorded = self.commit(paths, message);
        if recorded.is_err() {
            // Follow it again, as before.
            let _ = self.run(&["reset", "--quiet"]);
        }
        recorded
    }

    /// Links the repository to the empty one at `url`, and sends everything.
    pub fn connect(&self, url: &str) -> Result<()> {
        // An address is never read as an option, nor as a command to run.
        if url.trim().is_empty() || url.starts_with('-') || url.contains("::") {
            return Err(Error::Git {
                message: "not an address".to_string(),
            });
        }
        if let Some((setting, value)) = github::sign_in_for(url) {
            self.configure(setting, &value)?;
        }
        let listed = check_network(self.run(&["ls-remote", "--heads", "--", url])?)?;
        if !listed.stdout.iter().all(u8::is_ascii_whitespace) {
            return Err(Error::RemoteNotEmpty);
        }
        let _ = self.run(&["remote", "remove", "origin"]);
        check(self.run(&["remote", "add", "--", "origin", url])?)?;
        let sent = self
            .run(&["push", "--quiet", "--set-upstream", "origin", "HEAD"])
            .and_then(check_network);
        if let Err(error) = sent {
            let _ = self.run(&["remote", "remove", "origin"]);
            return Err(error);
        }
        // `FETCH_HEAD` dates the last exchange: this was one.
        let _ = self.run(&["fetch", "--quiet"]);
        Ok(())
    }

    pub fn configure(&self, name: &str, value: &str) -> Result<()> {
        check(self.run(&["config", "--local", name, value])?)?;
        Ok(())
    }

    fn commit_staged(&self, message: &str) -> Result<()> {
        // Nothing staged: nothing to commit, and that is fine.
        let unchanged = self
            .command()
            .args(["diff", "--cached", "--quiet"])
            .status()?
            .success();
        if unchanged {
            return Ok(());
        }
        // `--no-gpg-sign`, or each commit would ask for the passphrase.
        check(self.run(&["commit", "--quiet", "--no-gpg-sign", "--message", message])?)?;
        Ok(())
    }

    /// Receives what the remote has, then sends what it lacks.
    pub fn sync(&self) -> Result<SyncReport> {
        if !self.exists() {
            return Err(Error::NotARepository);
        }
        let upstream = self.upstream()?.ok_or(Error::NoRemote)?;

        check_network(self.run(&["fetch", "--quiet"])?)?;
        let received = self.log_range(&format!("HEAD..{upstream}"))?;
        if !received.is_empty() {
            let pulled = self.run(&["rebase", "--quiet", &upstream])?;
            if !pulled.status.success() {
                // Leave the store as it was. The person decides what to keep.
                let _ = self.run(&["rebase", "--abort"]);
                return Err(Error::Conflict);
            }
        }

        let sent = self.log_range(&format!("{upstream}..HEAD"))?;
        if !sent.is_empty() {
            check_network(self.run(&["push", "--quiet"])?)?;
        }
        Ok(SyncReport { received, sent })
    }

    /// The last `limit` changes, newest first. With `path`, only the changes
    /// that touched this file or folder of the store.
    pub fn log(&self, limit: usize, path: Option<&Path>) -> Result<Vec<Commit>> {
        if !self.exists() {
            return Ok(Vec::new());
        }
        let limit = format!("--max-count={limit}");
        let mut command = self.command();
        command.args(["log", LOG_FORMAT, &limit]);
        if let Some(path) = path {
            // An entry keeps its history across a rename. `--follow` only
            // works for one file: a folder is listed as it is.
            if path.extension().is_some_and(|extension| extension == "gpg") {
                command.arg("--follow");
            }
            command.arg("--").arg(path);
        }
        let output = command.output()?;
        // A repository without any commit yet has no log: not an error.
        Ok(parse_log(&String::from_utf8_lossy(&output.stdout)))
    }

    /// The versions of one file, newest first, across its renames. The
    /// change that deleted it is not a version: there is nothing to read.
    pub fn versions(&self, file: &Path) -> Result<Vec<Version>> {
        if !self.exists() {
            return Ok(Vec::new());
        }
        let output = self
            .command()
            // A merge that settled a conflict is a version too: its file is
            // compared with this Mac's side.
            .args([
                "log",
                "--follow",
                "--diff-merges=first-parent",
                "--name-status",
                VERSION_FORMAT,
                "--",
            ])
            .arg(file)
            .output()?;
        Ok(parse_versions(&String::from_utf8_lossy(&output.stdout)))
    }

    /// Every commit, newest first, with the files it touched: what the
    /// health check reads to date each password. Merges are left out.
    pub fn touched(&self) -> Result<Vec<(Commit, Vec<String>)>> {
        let output = self
            .command()
            .args(["log", "--no-merges", "--name-only", VERSION_FORMAT])
            .output()?;
        Ok(String::from_utf8_lossy(&output.stdout)
            .split('\u{1e}')
            .filter_map(|record| {
                let mut lines = record.lines().filter(|line| !line.is_empty());
                let commit = parse_log(lines.next()?).pop()?;
                Some((commit, lines.map(unquoted).collect()))
            })
            .collect())
    }

    /// Every time someone was taken off a folder, newest first, with the
    /// passwords the commit said to change ("Change clients/ovh" lines).
    pub fn unshared(&self) -> Result<Vec<(Commit, Vec<String>)>> {
        let output = self
            .command()
            .args([
                "log",
                "--no-merges",
                "--grep=^Unshare ",
                "--pretty=format:%x1e%H%x1f%an%x1f%at%x1f%s%x1f%b",
            ])
            .output()?;
        Ok(String::from_utf8_lossy(&output.stdout)
            .split('\u{1e}')
            .filter_map(|record| {
                let mut fields = record.splitn(5, '\u{1f}');
                let commit = Commit {
                    id: fields.next()?.trim().to_string(),
                    author: fields.next()?.to_string(),
                    date: fields.next()?.parse().ok()?,
                    message: fields.next()?.to_string(),
                };
                let paths = fields
                    .next()
                    .unwrap_or_default()
                    .lines()
                    .filter_map(|line| line.trim().strip_prefix("Change "))
                    .map(str::to_string)
                    .collect();
                Some((commit, paths))
            })
            .collect())
    }

    /// The files this Mac and the remote both changed since they parted,
    /// and differently. Reads what the last sync fetched: no network.
    pub fn conflicts(&self) -> Result<Vec<Conflict>> {
        let upstream = self.upstream()?.ok_or(Error::NoRemote)?;
        let tip = |name: &str| -> Result<String> {
            let output = check(self.run(&["rev-parse", "--verify", "--quiet", name])?)?;
            Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
        };
        let mine = tip("HEAD")?;
        let theirs = tip(&upstream)?;
        let base = check(self.run(&["merge-base", &mine, &theirs])?)?;
        let base = String::from_utf8_lossy(&base.stdout).trim().to_string();
        let changed = |tip: &str| -> Result<Vec<String>> {
            let output = check(self.run(&["diff", "--name-only", "--no-renames", &base, tip])?)?;
            Ok(String::from_utf8_lossy(&output.stdout)
                .lines()
                .map(unquoted)
                .collect())
        };
        let theirs_changed = changed(&theirs)?;
        let mut conflicts = Vec::new();
        for file in changed(&mine)? {
            if !theirs_changed.contains(&file) {
                continue;
            }
            let blob = |tip: &str| self.blob(tip, &file);
            if blob(&mine) == blob(&theirs) {
                continue;
            }
            // The last change of the file up to `tip`; since `base` for
            // the two sides.
            let side = |tip: &str, since_base: bool| -> Result<Option<Side>> {
                if blob(tip).is_none() {
                    return Ok(None);
                }
                let range = if since_base {
                    format!("{base}..{tip}")
                } else {
                    tip.to_string()
                };
                let last = self
                    .command()
                    .args(["log", LOG_FORMAT, "--max-count=1", &range, "--"])
                    .arg(&file)
                    .output()?;
                Ok(parse_log(&String::from_utf8_lossy(&last.stdout))
                    .pop()
                    .map(|last| Side {
                        tip: tip.to_string(),
                        last,
                    }))
            };
            conflicts.push(Conflict {
                mine: side(&mine, true)?,
                theirs: side(&theirs, true)?,
                base: side(&base, false)?,
                file,
            });
        }
        Ok(conflicts)
    }

    /// Starts merging the remote into this Mac's history, without
    /// committing: the files both sides changed are left to `settle`.
    pub fn begin_merge(&self) -> Result<()> {
        let upstream = self.upstream()?.ok_or(Error::NoRemote)?;
        // Fails when files conflict: that is expected, they are settled next.
        let output = self.run(&["merge", "--no-ff", "--no-commit", "--quiet", &upstream])?;
        let merging = self.root.join(".git/MERGE_HEAD").exists();
        if !output.status.success() && !merging {
            return Err(Error::Git {
                message: String::from_utf8_lossy(&output.stderr).trim().to_string(),
            });
        }
        Ok(())
    }

    /// Stages a file as settled: written again, or removed.
    pub fn stage(&self, file: &Path, exists: bool) -> Result<()> {
        let mut command = self.command();
        if exists {
            command.args(["add", "--"]);
        } else {
            command.args(["rm", "--quiet", "--force", "--ignore-unmatch", "--"]);
        }
        check(command.arg(file).output()?)?;
        Ok(())
    }

    /// Ends the merge with `message`, if nothing is left unsettled.
    /// Otherwise gives up the merge, leaving the store as it was.
    pub fn finish_merge(&self, message: &str) -> Result<()> {
        let unmerged = check(self.run(&["diff", "--name-only", "--diff-filter=U"])?)?;
        if !unmerged.stdout.iter().all(u8::is_ascii_whitespace) {
            self.abort_merge();
            return Err(Error::Conflict);
        }
        check(self.run(&["commit", "--quiet", "--no-gpg-sign", "--message", message])?)?;
        Ok(())
    }

    pub fn abort_merge(&self) {
        let _ = self.run(&["merge", "--abort"]);
    }

    /// The id of a file in a commit, if it is there.
    fn blob(&self, tip: &str, file: &str) -> Option<String> {
        let output = self
            .run(&["rev-parse", "--verify", "--quiet", &format!("{tip}:{file}")])
            .ok()?;
        output
            .status
            .success()
            .then(|| String::from_utf8_lossy(&output.stdout).trim().to_string())
    }

    /// A file as it was in a commit.
    pub fn file_at(&self, commit: &str, file: &str) -> Result<Vec<u8>> {
        // The id goes on a command line: only a commit id, nothing Git
        // could take for an option.
        if commit.is_empty() || !commit.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(Error::Git {
                message: format!("not a commit: {commit}"),
            });
        }
        let output = check(self.run(&["cat-file", "blob", &format!("{commit}:{file}")])?)?;
        Ok(output.stdout)
    }

    /// The name Git signs this person's changes with: `user.name`, else the
    /// one Git takes from the session. This is how a history tells "you"
    /// from the others.
    pub fn author(&self) -> Option<String> {
        let output = self.run(&["var", "GIT_AUTHOR_IDENT"]).ok()?;
        let identity = String::from_utf8_lossy(&output.stdout).to_string();
        let name = identity.split(" <").next()?.trim().to_string();
        (output.status.success() && !name.is_empty()).then_some(name)
    }

    /// The changes waiting to be sent, newest first.
    pub fn unsent(&self) -> Result<Vec<Commit>> {
        match self.upstream()? {
            Some(upstream) => self.log_range(&format!("{upstream}..HEAD")),
            None => Ok(Vec::new()),
        }
    }

    fn log_range(&self, range: &str) -> Result<Vec<Commit>> {
        let output = check(self.run(&["log", LOG_FORMAT, range])?)?;
        Ok(parse_log(&String::from_utf8_lossy(&output.stdout)))
    }

    /// The branch this one follows, "origin/main". A part of `status`, for
    /// half the time: the files are not looked at.
    fn upstream(&self) -> Result<Option<String>> {
        if !self.exists() {
            return Ok(None);
        }
        let output = self.run(&[
            "status",
            "--porcelain=v2",
            "--branch",
            "--untracked-files=no",
        ])?;
        Ok(String::from_utf8_lossy(&output.stdout)
            .lines()
            .find_map(|line| line.strip_prefix("# branch.upstream "))
            .map(str::to_string))
    }

    pub fn remote_url(&self) -> Option<String> {
        // Without a repository here, Git would answer for the one around.
        if !self.exists() {
            return None;
        }
        let output = self.run(&["config", "--get", "remote.origin.url"]).ok()?;
        let url = String::from_utf8_lossy(&output.stdout).trim().to_string();
        (output.status.success() && !url.is_empty()).then(|| without_credentials(&url))
    }

    /// Git touches `.git/FETCH_HEAD` on every fetch.
    fn last_sync(&self) -> Option<u64> {
        let modified = fs::metadata(self.root.join(".git/FETCH_HEAD"))
            .ok()?
            .modified()
            .ok()?;
        Some(modified.duration_since(UNIX_EPOCH).ok()?.as_secs())
    }

    fn run(&self, arguments: &[&str]) -> Result<Output> {
        Ok(self.command().args(arguments).output()?)
    }

    fn command(&self) -> Command {
        let mut command = Command::new(&self.program);
        command.arg("-C").arg(&self.root);
        // Names as they are: Git would write "caf\303\251" for "café".
        command.args(["-c", "core.quotePath=false"]);
        self.prepare(&mut command);
        command
    }

    /// The settings every Git call shares.
    fn prepare(&self, command: &mut Command) {
        command
            .stdin(Stdio::null())
            // Messages in English, so they can be recognised.
            .env("LC_ALL", "C")
            // A `git status` run by the sync would otherwise write the index
            // back as it read it, and could drop what a commit had just
            // staged at the same moment.
            .env("GIT_OPTIONAL_LOCKS", "0")
            // Never stop to ask a question nobody can answer.
            .env("GIT_TERMINAL_PROMPT", "0")
            // An entry named "wifi?" is that one, not "wifi1" and "wifi2".
            .env("GIT_LITERAL_PATHSPECS", "1")
            .env(
                "GIT_SSH_COMMAND",
                "ssh -o BatchMode=yes -o ConnectTimeout=10",
            );
    }
}

/// One commit per line: id, author, date, subject, split by a character
/// that never appears in them (the "unit separator").
const LOG_FORMAT: &str = "--pretty=format:%H%x1f%an%x1f%at%x1f%s";
/// The same, each commit opened by a "record separator": the names of the
/// files it touched follow it, one per line.
const VERSION_FORMAT: &str = "--pretty=format:%x1e%H%x1f%an%x1f%at%x1f%s";

/// The output of `git log --name-status` in `VERSION_FORMAT`. A line such
/// as "M\tmindlet/github.gpg" says what happened to the file; for a rename,
/// "R100\told.gpg\tnew.gpg", the name it took is the last.
fn parse_versions(text: &str) -> Vec<Version> {
    text.split('\u{1e}')
        .filter_map(|record| {
            let mut lines = record.lines().filter(|line| !line.is_empty());
            let commit = parse_log(lines.next()?).pop()?;
            let status = lines.next()?;
            if status.starts_with('D') {
                return None;
            }
            let file = unquoted(status.rsplit('\t').next()?);
            Some(Version { commit, file })
        })
        .collect()
}

/// Git writes a name that holds a quote or a backslash between quotes:
/// `"a \"b\".txt.gpg"`. The name as it is.
fn unquoted(name: &str) -> String {
    let Some(inside) = name
        .strip_prefix('"')
        .and_then(|name| name.strip_suffix('"'))
    else {
        return name.to_string();
    };
    let mut bytes = Vec::with_capacity(inside.len());
    let mut rest = inside.bytes();
    while let Some(byte) = rest.next() {
        if byte != b'\\' {
            bytes.push(byte);
            continue;
        }
        bytes.push(match rest.next() {
            Some(b'a') => 7,
            Some(b'b') => 8,
            Some(b't') => b'\t',
            Some(b'n') => b'\n',
            Some(b'v') => 11,
            Some(b'f') => 12,
            Some(b'r') => b'\r',
            // Three digits in base eight.
            Some(digit @ b'0'..=b'3') => {
                let mut value = digit - b'0';
                for digit in rest.by_ref().take(2) {
                    value = value.wrapping_mul(8).wrapping_add(digit.wrapping_sub(b'0'));
                }
                value
            }
            Some(other) => other,
            None => b'\\',
        });
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// The number in "git version 2.39.5 (Apple Git-154)": Apple adds its own
/// build after it.
fn parse_version(text: &str) -> String {
    let first = text.lines().next().unwrap_or_default();
    let version = first
        .split(' ')
        .find(|word| word.starts_with(|c: char| c.is_ascii_digit()));
    version.unwrap_or_default().to_string()
}

fn parse_log(text: &str) -> Vec<Commit> {
    text.lines()
        .filter_map(|line| {
            let mut fields = line.split('\u{1f}');
            Some(Commit {
                id: fields.next()?.to_string(),
                author: fields.next()?.to_string(),
                date: fields.next()?.parse().ok()?,
                message: fields.next()?.to_string(),
            })
        })
        .collect()
}

fn number(field: Option<&str>, sign: char) -> u32 {
    field
        .and_then(|field| field.strip_prefix(sign))
        .and_then(|field| field.parse().ok())
        .unwrap_or(0)
}

fn check(output: Output) -> Result<Output> {
    if output.status.success() {
        Ok(output)
    } else {
        Err(Error::Git {
            message: String::from_utf8_lossy(&output.stderr).trim().to_string(),
        })
    }
}

/// Like `check`, but a failure to reach the remote becomes `Offline`, and a
/// remote that is not there for this person `AccessDenied`: a server says the
/// same thing of a repository that is gone and of one it hides.
fn check_network(output: Output) -> Result<Output> {
    const UNREACHABLE: &[&str] = &[
        "Could not resolve host",
        "Could not resolve hostname",
        "Network is unreachable",
        "No route to host",
        "Connection timed out",
        "Operation timed out",
        "Connection refused",
        "Failed to connect",
    ];
    if !output.status.success() {
        let message = String::from_utf8_lossy(&output.stderr);
        if UNREACHABLE.iter().any(|sign| message.contains(sign)) {
            return Err(Error::Offline);
        }
        const REFUSED: &[&str] = &[
            "Repository not found",
            "does not appear to be a git repository",
            "Authentication failed",
            "Permission denied",
            "could not read Username",
            "The requested URL returned error: 403",
        ];
        if let Some(line) = message
            .lines()
            .find(|line| REFUSED.iter().any(|sign| line.contains(sign)))
        {
            let line = line.trim_start_matches("remote: ");
            let detail = line.trim_start_matches("fatal: ").trim();
            return Err(Error::AccessDenied {
                detail: without_credentials(detail),
            });
        }
    }
    check(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_version_whoever_built_git() {
        assert_eq!(parse_version("git version 2.47.1\n"), "2.47.1");
        assert_eq!(
            parse_version("git version 2.39.5 (Apple Git-154)\n"),
            "2.39.5"
        );
        assert_eq!(parse_version(""), "");
    }

    #[test]
    fn knows_who_signs_the_changes() {
        let folder = tempfile::tempdir().unwrap();
        let repository = Program::at(folder.path()).unwrap();
        repository.init().unwrap();
        check(
            repository
                .run(&["config", "user.name", "Ada Example"])
                .unwrap(),
        )
        .unwrap();
        assert_eq!(repository.author().as_deref(), Some("Ada Example"));
    }

    #[test]
    fn a_clone_left_empty_takes_the_only_branch() {
        let folder = tempfile::tempdir().unwrap();
        // A remote that says "master" and only holds "main".
        let source = Program::at(folder.path().join("source")).unwrap();
        fs::create_dir_all(&source.root).unwrap();
        source.init().unwrap();
        for arguments in [
            &["config", "user.name", "Ada Example"][..],
            &["config", "user.email", "ada@example.com"],
            &["commit", "--quiet", "--allow-empty", "-m", "First"],
            &["symbolic-ref", "HEAD", "refs/heads/master"],
        ] {
            check(source.run(arguments).unwrap()).unwrap();
        }
        let address = source.root.to_string_lossy().into_owned();
        let copy = Program::clone_from(&address, folder.path().join("copy")).unwrap();
        assert!(copy.settle_branch().unwrap());
        assert_eq!(copy.log(1, None).unwrap()[0].message, "First");
        assert_eq!(copy.status().unwrap().branch.as_deref(), Some("main"));
        // Nothing to do the second time.
        assert!(copy.settle_branch().unwrap());
    }

    /// An empty repository where Ada works.
    fn repository_in(folder: &Path) -> Program {
        let repository = Program::at(folder).unwrap();
        repository.init().unwrap();
        for arguments in [
            ["config", "user.name", "Ada Example"],
            ["config", "user.email", "ada@example.com"],
        ] {
            check(repository.run(&arguments).unwrap()).unwrap();
        }
        repository
    }

    #[cfg(unix)]
    #[test]
    fn what_could_not_be_recorded_does_not_go_with_the_next_change() {
        use std::os::unix::fs::PermissionsExt;

        let folder = tempfile::tempdir().unwrap();
        let repository = repository_in(folder.path());
        let [first, second] = ["first.gpg", "second.gpg"].map(|name| folder.path().join(name));
        let hook = folder.path().join(".git/hooks/pre-commit");
        fs::create_dir_all(hook.parent().unwrap()).unwrap();
        fs::write(&hook, "#!/bin/sh\nexit 1\n").unwrap();
        fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
        fs::write(&first, "x").unwrap();
        assert!(repository.commit(&[&first], "Add first").is_err());

        fs::remove_file(&hook).unwrap();
        fs::write(&second, "x").unwrap();
        repository.commit(&[&second], "Add second").unwrap();
        assert_eq!(repository.log(5, Some(Path::new("first.gpg"))).unwrap(), []);
    }

    #[test]
    fn a_name_is_not_a_pattern() {
        let folder = tempfile::tempdir().unwrap();
        let repository = repository_in(folder.path());
        let files = ["wifi?.gpg", "wifi1.gpg"].map(|name| folder.path().join(name));
        for file in &files {
            fs::write(file, "x").unwrap();
        }
        repository
            .commit(&[files[0].as_path()], "Add wifi?")
            .unwrap();
        // The other one was not taken along.
        assert_eq!(repository.log(5, Some(Path::new("wifi1.gpg"))).unwrap(), []);
    }

    #[test]
    fn an_empty_remote_stays_empty() {
        let folder = tempfile::tempdir().unwrap();
        let source = Program::at(folder.path().join("source")).unwrap();
        fs::create_dir_all(&source.root).unwrap();
        source.init().unwrap();
        let address = source.root.to_string_lossy().into_owned();
        let copy = Program::clone_from(&address, folder.path().join("copy")).unwrap();
        assert!(!copy.settle_branch().unwrap());
    }

    #[test]
    fn reads_a_name_between_quotes() {
        for (written, name) in [
            ("a/b.gpg", "a/b.gpg"),
            (r#""a/\"b\".txt.gpg""#, r#"a/"b".txt.gpg"#),
            (r#""a\\b\tc\001é""#, "a\\b\tc\u{1}é"),
        ] {
            assert_eq!(unquoted(written), name);
        }
    }

    #[test]
    fn reads_a_log() {
        let commits = parse_log("abc\u{1f}Ada\u{1f}1764806400\u{1f}Add mindlet/github\n");
        assert_eq!(commits.len(), 1);
        assert_eq!(commits[0].author, "Ada");
        assert_eq!(commits[0].date, 1764806400);
        assert_eq!(commits[0].message, "Add mindlet/github");
    }
}
