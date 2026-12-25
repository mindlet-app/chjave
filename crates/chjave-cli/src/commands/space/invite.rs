//! `chjave space invite clients nour`: opens the repository to an account
//! of GitHub. That gives the names, not the secrets: those come with
//! `chjave space accept`, once the key was checked.

use chjave_core::dev::quote;
use chjave_core::github::{GitHub, repository_of};
use chjave_core::{Error, store::Store};
use serde::Serialize;

use super::{InviteArgs, LABELS, find, github, login};
use crate::commands::question;
use crate::context::Ctx;
use crate::exit::{Exit, Failure, Outcome};
use crate::history::remote_label;
use crate::style::{Line, pad_right};

#[derive(Serialize)]
struct Report<'a> {
    folder: &'a str,
    /// "owner/name".
    repository: &'a str,
    invited: &'a str,
}

pub fn run(ctx: &Ctx, args: &InviteArgs) -> Outcome {
    let store = ctx.store()?;
    let space = find(ctx, &store, &args.space)?;
    let login = login(ctx, &args.login)?;
    invite(ctx, &store, &space, &login, args.yes)
}

/// Invites `login` to a space that already has its repository.
pub fn invite(ctx: &Ctx, store: &Store, space: &str, login: &str, yes: bool) -> Outcome {
    let m = &ctx.m;
    let url = store.space_of(space)?.repository.status()?.remote_url;
    let Some(url) = url else {
        return Err(Failure::Message {
            text: m.space_has_no_repository(space),
            detail: Some(format!(
                "{}chjave space share {} --with {}",
                m.space_to_give_it_one(),
                quote(space),
                quote(login)
            )),
            exit: Exit::Remote,
        });
    };
    let Some(repository) = repository_of(&url) else {
        return Err(Failure::Message {
            text: m.space_not_on_github(space, &remote_label(&url)),
            detail: Some(format!(
                "{}chjave space join {}",
                m.space_give_access_there(),
                quote(&url)
            )),
            exit: Exit::Usage,
        });
    };
    let (github, _) = github(ctx, "")?;

    let row = |label: &str| Line::more().dim(pad_right(label, LABELS));
    ctx.err.line(row(m.label_folder()).strong(space));
    ctx.err
        .line(row(m.label_repository()).text(format!("github.com/{repository}")));
    ctx.err.blank();
    ctx.err
        .line(Line::more().text(m.space_what_they_see(login)));
    if !question::confirm(ctx, &m.space_invite_question(space, login), yes)? {
        return Ok(Exit::Error);
    }
    send(ctx, &github, &repository, login)?;
    if ctx.json {
        ctx.print_json(&Report {
            folder: space,
            repository: &repository,
            invited: login,
        });
    }
    ctx.err.blank();
    ctx.err
        .line(Line::ok().strong(m.space_invited(login, space)));
    for line in what_next(ctx, space, &repository) {
        ctx.err.line(line);
    }
    Ok(Exit::Ok)
}

/// Asks GitHub, and says it plainly when there is no such account.
pub fn send(ctx: &Ctx, github: &GitHub, repository: &str, login: &str) -> Result<(), Failure> {
    github
        .invite(repository, login)
        .map_err(|error| match error {
            Error::GitHub { message } if message.contains("404") => Failure::Message {
                text: ctx.m.space_no_such_account(login),
                detail: Some(ctx.m.space_no_such_account_why(repository)),
                exit: Exit::NotFound,
            },
            error => error.into(),
        })
}

/// The two steps that are left: theirs, then yours.
pub fn what_next(ctx: &Ctx, space: &str, address: &str) -> Vec<Line> {
    let m = &ctx.m;
    vec![
        Line::more()
            .dim(m.space_on_their_side())
            .text(format!("chjave space join {}", quote(address))),
        Line::more()
            .dim(m.space_then_here())
            .text(format!("chjave space accept {}", quote(space))),
    ]
}
