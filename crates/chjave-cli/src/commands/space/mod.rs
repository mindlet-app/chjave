//! `chjave space`: the folders shared through a repository of their own.
//!
//! A folder of the store may be a space: a Git repository apart, that
//! colleagues have too. They see that one, never the rest of the store.
//! Alone, the command lists them (`list.rs`). `share` makes one (`share.rs`),
//! `join` brings the one of somebody else (`join.rs`), `invite` opens its
//! repository to an account of GitHub (`invite.rs`), `accept` lets who
//! joined read it (`accept.rs`), `leave` takes it off this machine
//! (`leave.rs`).
//!
//! Two doors, and each has its key: the repository gives the names, the
//! public keys in the folder give the secrets. The first is opened by
//! GitHub, the second only once a fingerprint was read aloud.

mod accept;
mod invite;
mod join;
mod leave;
mod list;
mod share;
pub mod state;

use chjave_core::Error;
use chjave_core::dev::quote;
use chjave_core::github::{self, GitHub};
use chjave_core::store::Store;
use clap::{Args, Subcommand};

use super::places;
use crate::context::Ctx;
use crate::exit::{Exit, Failure, Outcome};
use crate::history::{remote_host, remote_label};

/// The width of the column of labels.
const LABELS: usize = 15;

#[derive(Args, Debug)]
#[command(disable_help_subcommand = true)]
pub struct SpaceArgs {
    #[command(subcommand)]
    pub action: Option<Action>,
}

#[derive(Subcommand, Debug)]
pub enum Action {
    List,
    Share(ShareArgs),
    Join(JoinArgs),
    Invite(InviteArgs),
    Accept(AcceptArgs),
    Leave(LeaveArgs),
}

#[derive(Args, Debug)]
pub struct ShareArgs {
    #[arg(value_name = "FOLDER")]
    pub folder: String,

    /// An account of GitHub.
    #[arg(long, value_name = "LOGIN")]
    pub with: Option<String>,

    #[arg(long, value_name = "ADDRESS", conflicts_with_all = ["name", "owner"])]
    pub url: Option<String>,

    #[arg(long, value_name = "NAME")]
    pub name: Option<String>,

    #[arg(long, value_name = "ACCOUNT")]
    pub owner: Option<String>,

    #[arg(short, long)]
    pub yes: bool,
}

#[derive(Args, Debug)]
pub struct JoinArgs {
    #[arg(value_name = "ADDRESS")]
    pub address: Option<String>,

    #[arg(long = "as", value_name = "FOLDER")]
    pub folder: Option<String>,
}

#[derive(Args, Debug)]
pub struct InviteArgs {
    #[arg(value_name = "SPACE")]
    pub space: String,

    #[arg(value_name = "LOGIN")]
    pub login: String,

    #[arg(short, long)]
    pub yes: bool,
}

#[derive(Args, Debug)]
pub struct AcceptArgs {
    #[arg(value_name = "SPACE")]
    pub space: String,

    #[arg(long, value_name = "FINGERPRINT")]
    pub fingerprint: Option<String>,

    #[arg(short, long)]
    pub yes: bool,
}

#[derive(Args, Debug)]
pub struct LeaveArgs {
    #[arg(value_name = "SPACE")]
    pub space: String,

    #[arg(long)]
    pub force: bool,

    #[arg(short, long)]
    pub yes: bool,
}

pub fn run(ctx: &Ctx, args: &SpaceArgs) -> Outcome {
    match &args.action {
        None | Some(Action::List) => list::run(ctx),
        Some(Action::Share(args)) => share::run(ctx, args),
        Some(Action::Join(args)) => join::run(ctx, args),
        Some(Action::Invite(args)) => invite::run(ctx, args),
        Some(Action::Accept(args)) => accept::run(ctx, args),
        Some(Action::Leave(args)) => leave::run(ctx, args),
    }
}

/// The space `typed` means, or an error that says which ones there are.
fn find(ctx: &Ctx, store: &Store, typed: &str) -> Result<String, Failure> {
    let m = &ctx.m;
    let folder = typed.trim_matches('/');
    let spaces = store.space_folders()?;
    if spaces.iter().any(|space| space == folder) {
        return Ok(folder.to_string());
    }
    let detail = if spaces.is_empty() {
        format!("{}chjave space share {}", m.space_to_make_one(), {
            let is_folder = !folder.is_empty() && places::is_folder(store, folder);
            if is_folder {
                quote(folder)
            } else {
                m.space_a_folder().to_string()
            }
        })
    } else {
        format!("{}{}", m.space_those_there(), spaces.join(", "))
    };
    Err(Failure::Message {
        text: m.space_not_one(places::word(folder)),
        detail: Some(detail),
        exit: Exit::NotFound,
    })
}

/// The program of GitHub, and the account it is signed in with. `otherwise`
/// says how to do without it.
fn github(ctx: &Ctx, otherwise: &str) -> Result<(GitHub, String), Failure> {
    let m = &ctx.m;
    let refuse = |text: &str, detail: &str| Failure::Message {
        text: text.to_string(),
        detail: Some(format!("{detail} {otherwise}")),
        exit: Exit::Remote,
    };
    let Some(github) = GitHub::find() else {
        return Err(refuse(m.space_no_gh(), m.space_install_gh()));
    };
    match github.account() {
        Ok(Some(account)) => Ok((github, account)),
        Ok(None) => Err(refuse(&m.space_gh_signed_out(), m.space_sign_in_gh())),
        Err(error) => Err(unreachable(ctx, error, "https://github.com/")),
    }
}

/// An error that came while talking to `address`, before it is the remote
/// of anything: the store cannot tell which host did not answer.
fn unreachable(ctx: &Ctx, error: Error, address: &str) -> Failure {
    match error {
        Error::Offline => {
            let host = remote_host(address).unwrap_or_else(|| remote_label(address));
            Failure::Message {
                text: ctx.m.offline(&host),
                detail: None,
                exit: Exit::Remote,
            }
        }
        error => error.into(),
    }
}

/// "@nour" and "nour" are the same account. Refused before anything is done
/// when no account could be called so.
fn login(ctx: &Ctx, typed: &str) -> Result<String, Failure> {
    let login = typed.trim().trim_start_matches('@');
    let is_login = !login.is_empty()
        && !login.starts_with('-')
        && login.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    if is_login {
        Ok(login.to_string())
    } else {
        Err(Failure::Usage(ctx.m.space_not_a_login(typed)))
    }
}

/// True when `name` can be the name of a repository.
fn is_repository_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with(['-', '.'])
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// "aurore/pass-clients", as GitHub itself writes it, for an address or
/// for this very form.
fn repository_named(typed: &str) -> Option<String> {
    github::repository_of(typed).or_else(|| {
        let (owner, name) = typed.split_once('/')?;
        let is_short = is_repository_name(owner) && is_repository_name(name);
        (is_short && !std::path::Path::new(typed).exists()).then(|| typed.to_string())
    })
}

/// A space cannot hold another, nor be inside one. The core checks it too;
/// here it is said before anything is asked.
fn refuse_overlap(spaces: &[String], folder: &str) -> Result<(), Failure> {
    let overlaps = spaces.iter().any(|space| {
        space == folder
            || space.starts_with(&format!("{folder}/"))
            || folder.starts_with(&format!("{space}/"))
    });
    if overlaps {
        return Err(Error::SpaceOverlap {
            path: folder.to_string(),
        }
        .into());
    }
    Ok(())
}

/// A name a folder can have, as the core checks it.
fn is_folder_name(folder: &str) -> bool {
    folder
        .split('/')
        .all(|part| !part.is_empty() && !part.starts_with('.') && part.trim() == part)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_repository_is_recognised_however_it_is_written() {
        for typed in [
            "aurore/pass-clients",
            "https://github.com/aurore/pass-clients",
            "git@github.com:aurore/pass-clients.git",
        ] {
            assert_eq!(
                repository_named(typed).as_deref(),
                Some("aurore/pass-clients"),
                "{typed}"
            );
        }
        for typed in [
            "https://gitlab.com/aurore/pass.git",
            "/srv/git/clients.git",
            "../clients",
            "a/b/c",
            "clients",
        ] {
            assert_eq!(repository_named(typed), None, "{typed}");
        }
    }

    #[test]
    fn a_folder_has_the_name_the_store_allows() {
        assert!(is_folder_name("clients") && is_folder_name("nos clients/aurore"));
        for name in ["", "a//b", ".git", "a/.b", " a"] {
            assert!(!is_folder_name(name), "{name}");
        }
    }
}
