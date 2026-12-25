//! Bare `chjave`: find an entry, copy its password, in one gesture.
//!
//! The list is sorted by use and its first line is selected, so `chjave`
//! then `↵` is enough for the most used account. When the selector closes
//! one line stays in the shell: what is in the clipboard, and when it will
//! be cleared (clig.dev: "if you change state, tell the user").
//!
//! In a script or a pipe nobody can choose: bare `chjave` then prints the
//! short help (clig.dev: nothing interactive without a terminal).

use std::io::{self, IsTerminal};

use chjave_core::clock;
use chjave_core::otp::Totp;
use chjave_core::store::Store;

use super::space::state;
use super::{copied_line, copy, help};
use crate::context::{self, Ctx};
use crate::exit::{Exit, Failure, Outcome};
use crate::picker::state::{Choice, State};
use crate::picker::view::Details;
use crate::picker::{self};
use crate::style::{Line, Paint, Role};

pub fn run(ctx: &Ctx, query: &[String]) -> Outcome {
    let m = &ctx.m;
    let someone_is_there = io::stdin().is_terminal()
        && ctx.out.is_terminal()
        && ctx.out.paint() != Paint::Nothing
        && !ctx.no_input;
    if !someone_is_there {
        for line in help::short(m) {
            ctx.err.line(line);
        }
        return Err(Failure::Quiet(Exit::Usage));
    }

    let store = ctx.store()?;
    let mut entries = store.entries()?;
    if entries.is_empty() {
        ctx.err.line(Line::new().text(m.store_is_empty()));
        ctx.err
            .line(Line::new().dim(m.to_add_an_entry()).text("chjave add"));
        return Ok(Exit::Ok);
    }

    let usage = context::load_usage();
    usage.sort(&mut entries, ctx.clock.now());
    let details = Details {
        usage,
        sync: sync_label(ctx, &store),
    };
    let state = State::new(entries, &query.join(" "));
    let choice = picker::choose(state, &details, m, &ctx.clock, ctx.out.paint())
        .map_err(|error| Failure::with_detail(m.unexpected(), error.to_string()))?;

    // The selector is closed and the terminal is back to normal here: if
    // GnuPG needs the passphrase, it can ask for it.
    match choice {
        Choice::Quit => Ok(Exit::Ok),
        Choice::Interrupted => Ok(Exit::Interrupted),
        Choice::Password(entry) => {
            let secret = store.read(&entry.path)?;
            ctx.remember(&entry.path, &secret, true);
            let seconds = copy(ctx, &secret.password)?;
            ctx.err
                .line(copied_line(m.copied(&entry.path), m.cleared_in(seconds)));
            Ok(Exit::Ok)
        }
        Choice::Otp(entry) => {
            let secret = store.read(&entry.path)?;
            ctx.remember(&entry.path, &secret, true);
            let uri = secret.otp_uri.as_deref().ok_or_else(|| Failure::NoOtp {
                path: entry.path.clone(),
            })?;
            let code = Totp::from_uri(uri)?.code_at(clock::now());
            copy(ctx, &code.code)?;
            ctx.err.line(copied_line(
                m.otp_copied(&entry.path),
                m.it_changes_in(code.remaining),
            ));
            Ok(Exit::Ok)
        }
    }
}

/// The state of the sync, for the footer of the selector: every space
/// together. Read from the repositories without any network. Empty when
/// nothing has a remote.
fn sync_label(ctx: &Ctx, store: &Store) -> Line {
    let m = &ctx.m;
    let states = state::all(store).unwrap_or_default();
    let linked = || {
        states
            .iter()
            .map(|state| &state.sync)
            .filter(|sync| sync.upstream.is_some())
    };
    let ahead: u32 = linked().map(|sync| sync.ahead).sum();
    let behind: u32 = linked().map(|sync| sync.behind).sum();
    if linked().next().is_none() {
        Line::new()
    } else if ahead > 0 {
        Line::new().push(Role::Good, format!(" {} ", m.to_send(ahead as usize)))
    } else if behind > 0 {
        Line::new().dim(m.to_receive(behind as usize))
    } else {
        Line::new().dim(format!("{} ", m.synced())).text("■")
    }
}
