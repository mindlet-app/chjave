//! `chjave space leave clients`: takes a shared folder off this machine.
//! The repository keeps it, and so do the others. Deleting it for everybody
//! is another thing, and no command does that.
//!
//! The repository is asked first whether it has everything: it may be gone,
//! and this the last copy. If it does not answer, nothing is removed, and
//! `--force` is there for who knows better.

use chjave_core::Error;
use chjave_core::dev::quote;
use chjave_core::github::repository_of;
use chjave_core::store::Store;
use serde::Serialize;

use super::{LABELS, LeaveArgs, find, unreachable};
use crate::commands::share::while_waiting;
use crate::commands::sync::{sync_space, told};
use crate::commands::{DOT, places, question};
use crate::context::{Ctx, change_usage, quoted_path};
use crate::errors;
use crate::exit::{Exit, Failure, Outcome};
use crate::history::remote_label;
use crate::style::{Line, pad_right};

#[derive(Serialize)]
struct Report<'a> {
    folder: &'a str,
    /// Where it still is, as far as this machine knows.
    remote: Option<&'a str>,
    /// The entries that are no longer here.
    entries: &'a [String],
    /// False with `--force`: nobody checked that the remote has them.
    checked: bool,
}

pub fn run(ctx: &Ctx, args: &LeaveArgs) -> Outcome {
    let m = &ctx.m;
    let store = ctx.store()?;
    let space = find(ctx, &store, &args.space)?;
    let entries = places::entries_in(&store, &space)?;
    let url = store.space_of(&space)?.repository.status()?.remote_url;
    let label = url.as_deref().map(remote_label);
    if label.is_none() && !args.force {
        // Never sent anywhere: there is nothing to ask, and all to lose.
        return Err(Failure::Message {
            text: m.space_has_no_repository(&space),
            detail: Some(format!(
                "{} {}chjave space share {}",
                m.space_would_be_lost(entries.len()),
                m.space_to_give_it_one(),
                quote(&space)
            )),
            exit: Exit::Remote,
        });
    }

    let row = |label: &str| Line::more().dim(pad_right(label, LABELS));
    let count = m.entries(entries.len());
    ctx.err.line(
        row(m.label_folder())
            .strong(space.as_str())
            .dim(format!("{DOT}{count}")),
    );
    if let Some(label) = &label {
        ctx.err.line(row(m.label_repository()).text(label.as_str()));
    }
    ctx.err.blank();
    ctx.err.line(if args.force {
        Line::warn().strong(m.space_may_be_lost(entries.len()))
    } else {
        Line::more().text(m.space_the_others_keep_it(entries.len()))
    });
    if !question::confirm(ctx, &m.space_leave_question(&space), args.yes)? {
        return Ok(Exit::Error);
    }
    if args.force {
        store.drop_space(&space)?;
    } else {
        let label = label.as_deref().unwrap_or_default();
        let left = while_waiting(ctx, &m.space_checking(label), || store.leave_space(&space));
        if let Err(error) = left {
            let url = url.as_deref().unwrap_or_default();
            return Err(still_here(ctx, &store, &space, url, entries.len(), error));
        }
    }

    change_usage(|usage| entries.iter().for_each(|path| usage.forget(path)));
    // The store stopped setting the folder aside: that is a change too.
    let sending = told(ctx, &store, sync_space(&store, ""));
    if ctx.json {
        ctx.print_json(&Report {
            folder: &space,
            remote: url.as_deref(),
            entries: &entries,
            checked: !args.force,
        });
    }
    if !args.yes {
        ctx.err.blank();
    }
    ctx.err.line(
        Line::ok()
            .strong(m.space_left(&space))
            .dim(format!("{DOT}{count}")),
    );
    if let (Some(url), false) = (url, args.force) {
        let address = repository_of(&url).unwrap_or(url);
        ctx.err
            .line(Line::more().dim(m.space_to_come_back()).text(format!(
                "chjave space join {} --as {}",
                quote(&address),
                quote(&space)
            )));
    }
    if let Some(warning) = sending.warning {
        ctx.err.line(warning);
    }
    Ok(Exit::Ok)
}

/// Says why the space is still here, what is at stake, and the way out.
fn still_here(
    ctx: &Ctx,
    store: &Store,
    space: &str,
    url: &str,
    entries: usize,
    error: Error,
) -> Failure {
    let m = &ctx.m;
    let uncommitted = store
        .space_of(space)
        .and_then(|space| space.repository.status())
        .map_or(0, |status| status.uncommitted);
    let failure = match error {
        // Not something a sync would send.
        Error::Unsent if uncommitted > 0 => Failure::Message {
            text: m.space_not_recorded(space, uncommitted as usize),
            detail: Some(format!(
                "{}git -C {} status",
                m.space_to_see_them(),
                quoted_path(&store.root().join(space))
            )),
            exit: Exit::Remote,
        },
        // Its own advice names the repository of the space.
        Error::Conflict => Failure::InSpaces(crate::commands::sync::NotSynced {
            spaces: vec![space.to_string()],
            error: Error::Conflict,
            is_partial: false,
        }),
        error => unreachable(ctx, error, url),
    };
    errors::report(ctx, "space", &failure);
    ctx.err.blank();
    ctx.err
        .line(Line::more().text(m.space_still_here(space, entries)));
    ctx.err.line(
        Line::more()
            .dim(m.space_leave_anyway())
            .text(format!("chjave space leave {} --force", quote(space))),
    );
    Failure::Quiet(failure.exit())
}
