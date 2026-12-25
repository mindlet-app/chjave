//! `chjave space join`: brings the shared folder of somebody else.
//!
//! Without an address, it is one of the invitations GitHub holds for you.
//! The names come at once. To read, your public key goes in the folder, and
//! somebody who is already there checks it with you: so the last thing said
//! is the fingerprint to read them.

use chjave_core::Error;
use chjave_core::dev::quote;
use chjave_core::github::{GitHub, Invitation};
use chjave_core::gpg::Gpg;
use chjave_core::keys::KnownKeys;
use chjave_core::share;
use chjave_core::store::Store;
use serde::Serialize;

use super::list::waiting;
use super::{JoinArgs, github, is_folder_name, refuse_overlap, repository_named, unreachable};
use crate::commands::share::while_waiting;
use crate::commands::sync::{sync_space, told};
use crate::commands::{DOT, places, question};
use crate::context::Ctx;
use crate::errors;
use crate::exit::{Exit, Failure, Outcome};
use crate::history::remote_label;
use crate::style::{Line, clean};

#[derive(Serialize)]
struct Report<'a> {
    folder: &'a str,
    remote: &'a str,
    entries: usize,
    /// False until somebody of the space lets you in.
    can_read: bool,
    /// Your fingerprint, to read to them.
    fingerprint: &'a str,
    /// True when your key reached the others.
    sent: bool,
}

/// What is about to come.
struct Arrival {
    address: String,
    /// "owner/name", when it is on GitHub.
    repository: Option<String>,
    /// To accept before the repository can be read.
    invitation: Option<(GitHub, u64)>,
}

pub fn run(ctx: &Ctx, args: &JoinArgs) -> Outcome {
    let m = &ctx.m;
    let store = ctx.store()?;
    let gpg = Gpg::find()?;
    // Without a key of yours there is nobody to let in: known now, not once
    // the invitation is spent.
    let own = share::own_key(&store, &gpg)?;
    let chosen = args
        .folder
        .as_deref()
        .map(|folder| folder.trim_matches('/'));
    if let Some(folder) = chosen {
        check_name(ctx, &store, folder)?;
    }
    let arrival = match &args.address {
        Some(typed) => from_address(typed)?,
        None => from_invitations(ctx)?,
    };
    let folder = match chosen {
        Some(folder) => folder.to_string(),
        None => name_for(ctx, &store, &arrival)?,
    };

    let label = remote_label(&arrival.address);
    let joined = while_waiting(ctx, &m.space_fetching(&label), || {
        if let Some((github, invitation)) = &arrival.invitation {
            github.accept(*invitation)?;
        }
        share::join_space(&store, &gpg, &arrival.address, &folder)
    });
    if let Err(error) = joined {
        let was_invited = arrival.invitation.is_some();
        let failure = unreachable(ctx, error, &arrival.address);
        errors::report(ctx, "space", &failure);
        if let (true, Some(repository)) = (was_invited, &arrival.repository) {
            // GitHub does not show an accepted invitation again.
            ctx.err
                .line(Line::more().dim(m.space_to_go_on()).text(format!(
                    "chjave space join {} --as {}",
                    quote(repository),
                    quote(&folder)
                )));
        }
        return Err(Failure::Quiet(failure.exit()));
    }

    // Your key has to reach the others, or nobody sees that you ask.
    let sent = sync_space(&store, &folder);
    let rest = told(ctx, &store, sync_space(&store, ""));
    let door = share::door(&store, &KnownKeys::from(&gpg), &folder)?;
    let entries = places::entries_in(&store, &folder)?.len();
    if ctx.json {
        ctx.print_json(&Report {
            folder: &folder,
            remote: &arrival.address,
            entries,
            can_read: door.yours_waiting.is_none(),
            fingerprint: &own,
            sent: sent.is_ok(),
        });
    }
    ctx.err.line(
        Line::ok()
            .strong(m.space_joined(&folder))
            .dim(format!("{DOT}{}{DOT}{label}", m.entries(entries))),
    );
    if let Err(failed) = sent {
        ctx.err.blank();
        ctx.err.line(Line::warn().text(m.space_request_not_sent()));
        let failure = Failure::from(failed);
        errors::report(ctx, "space", &failure);
        return Err(Failure::Quiet(failure.exit()));
    }
    if let Some(key) = &door.yours_waiting {
        ctx.err.blank();
        for line in waiting(ctx, &folder, key) {
            ctx.err.line(line);
        }
        ctx.err.line(
            Line::more()
                .dim(m.space_they_then_type())
                .text(format!("chjave space accept {}", m.space_a_folder())),
        );
    } else if !door.to_check.is_empty() {
        let names: Vec<String> = door
            .to_check
            .iter()
            .map(|request| clean(request.key.name()))
            .collect();
        ctx.err
            .line(Line::more().text(m.space_you_read_but(&names)));
        ctx.err.line(
            Line::more()
                .dim(m.space_call_then())
                .text(format!("chjave space accept {}", quote(&folder))),
        );
    }
    if let Some(warning) = rest.warning {
        ctx.err.line(warning);
    }
    Ok(Exit::Ok)
}

/// An address, or "owner/name" for GitHub. Accepts the invitation that goes
/// with it, if there is one: typing it is saying yes.
fn from_address(typed: &str) -> Result<Arrival, Failure> {
    let Some(repository) = repository_named(typed) else {
        return Ok(Arrival {
            address: typed.to_string(),
            repository: None,
            invitation: None,
        });
    };
    let is_short = repository == typed;
    let found = GitHub::find();
    let address = match &found {
        _ if !is_short => typed.to_string(),
        Some(github) => github.address(&repository)?,
        None => format!("https://github.com/{repository}.git"),
    };
    // Without GitHub's program the repository may still open: Git knows its
    // own ways to sign in.
    let invitation = found.and_then(|github| {
        let invitations = github.invitations().ok()?;
        let one = invitations
            .iter()
            .find(|one| one.repository.eq_ignore_ascii_case(&repository))?;
        Some((github, one.id))
    });
    Ok(Arrival {
        address,
        repository: Some(repository),
        invitation,
    })
}

/// One of the invitations GitHub holds. They may be about anything, code
/// included: never taken without being asked.
fn from_invitations(ctx: &Ctx) -> Result<Arrival, Failure> {
    let m = &ctx.m;
    let (github, account) = github(ctx, m.space_or_give_an_address())?;
    let mut invitations = github
        .invitations()
        .map_err(|error| unreachable(ctx, error, "https://github.com/"))?;
    if invitations.is_empty() {
        return Err(Failure::Message {
            text: m.space_no_invitation(&account),
            detail: Some(format!(
                "{}chjave space join {}",
                m.space_with_an_address(),
                m.word_address()
            )),
            exit: Exit::NotFound,
        });
    }
    if !ctx.can_ask() {
        let names: Vec<&str> = invitations
            .iter()
            .map(|one| one.repository.as_str())
            .collect();
        return Err(Failure::Message {
            text: m.space_invited_to(&names.join(", ")),
            detail: Some(format!(
                "{}chjave space join {}",
                m.space_to_join_it(),
                quote(names[0])
            )),
            exit: Exit::Usage,
        });
    }
    let said = |one: &Invitation| {
        let line = Line::new()
            .strong(clean(&one.repository))
            .dim(format!("{DOT}{}", m.space_from(&clean(&one.from))));
        if one.is_space {
            line
        } else {
            line.text(format!("{DOT}{}", m.space_not_made_here()))
        }
    };
    let index = if let [one] = invitations.as_slice() {
        ctx.err.line(Line::new().text("  ").join(said(one)));
        if !question::confirm(ctx, m.space_join_question(), false)? {
            return Err(Failure::Quiet(Exit::Error));
        }
        0
    } else {
        for (index, one) in invitations.iter().enumerate() {
            let number = Line::new().dim(format!("  {}  ", index + 1));
            ctx.err.line(number.join(said(one)));
        }
        ctx.err.blank();
        question::ask_number(ctx, m.space_which_invitation(), invitations.len())? - 1
    };
    ctx.err.blank();
    let one = invitations.swap_remove(index);
    Ok(Arrival {
        address: github.address(&one.repository)?,
        repository: Some(one.repository),
        invitation: Some((github, one.id)),
    })
}

/// The name of the folder here: the one of the repository, unless it is
/// taken.
fn name_for(ctx: &Ctx, store: &Store, arrival: &Arrival) -> Result<String, Failure> {
    let m = &ctx.m;
    let source = arrival.repository.as_deref().unwrap_or(&arrival.address);
    let name = suggested(source);
    let Err(problem) = check_name(ctx, store, &name) else {
        return Ok(name);
    };
    if !ctx.can_ask() {
        return Err(problem);
    }
    loop {
        if is_folder_name(&name) {
            ctx.err.line(Line::warn().text(m.space_name_taken(&name)));
        }
        let typed = question::ask_text(ctx, m.space_which_name())?;
        let typed = typed.trim_matches('/');
        match check_name(ctx, store, typed) {
            Ok(()) => return Ok(typed.to_string()),
            Err(problem) => errors::report(ctx, "space", &problem),
        }
    }
}

/// Refuses a name that something in the store already has.
fn check_name(ctx: &Ctx, store: &Store, folder: &str) -> Result<(), Failure> {
    if !is_folder_name(folder) {
        return Err(Error::InvalidName {
            path: folder.to_string(),
        }
        .into());
    }
    if places::is_folder(store, folder) || store.contains(folder) {
        return Err(Failure::Message {
            text: ctx.m.space_name_taken(folder),
            detail: Some(ctx.m.space_choose_another_name().to_string()),
            exit: Exit::Usage,
        });
    }
    refuse_overlap(&store.space_folders()?, folder)
}

/// "clients" for "aurore/pass-clients": the name of the repository without
/// the "pass-" Chjave puts there.
fn suggested(source: &str) -> String {
    let last = source
        .trim_end_matches('/')
        .rsplit(['/', ':'])
        .next()
        .unwrap_or_default();
    let last = last.strip_suffix(".git").unwrap_or(last);
    last.strip_prefix("pass-").unwrap_or(last).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folder_takes_the_name_of_the_repository() {
        for (source, name) in [
            ("aurore/pass-clients", "clients"),
            ("https://github.com/aurore/pass-clients.git", "clients"),
            ("git@example.com:secrets.git", "secrets"),
            ("/srv/git/equipe/", "equipe"),
        ] {
            assert_eq!(suggested(source), name);
        }
    }
}
