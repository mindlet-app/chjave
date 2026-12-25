//! `chjave space accept clients`: lets who joined read the folder.
//!
//! The repository brought their public key, and anybody who can write there
//! could have put it. So it goes through the very same check as a key that
//! came in a file (`share/add.rs`): its owner reads the fingerprint aloud.
//! `--yes` does not answer that, only `--fingerprint` does.

use chjave_core::gpg::Gpg;
use chjave_core::keys::KnownKeys;
use chjave_core::share::{Request, door};
use chjave_core::store::Store;
use unicode_width::UnicodeWidthStr;

use super::{AcceptArgs, find};
use crate::commands::share::add::{self, Answers, Offer};
use crate::commands::share::{Place, spoken};
use crate::commands::{question, sync};
use crate::context::Ctx;
use crate::exit::{Exit, Failure, Outcome};
use crate::style::{Line, clean, pad_right};

pub fn run(ctx: &Ctx, args: &AcceptArgs) -> Outcome {
    let m = &ctx.m;
    let store = ctx.store()?;
    let gpg = Gpg::find()?;
    let space = find(ctx, &store, &args.space)?;
    let known = KnownKeys::from(&gpg);
    let mut waiting = at_the_door(&store, &known, &space)?;
    if waiting.is_empty() {
        // They may have joined a minute ago.
        match sync::sync_space(&store, &space) {
            Ok(_) => waiting = at_the_door(&store, &known, &space)?,
            // On this Mac only: nobody can have joined.
            Err(failed) if matches!(failed.error, chjave_core::Error::NoRemote) => {}
            Err(failed) => return Err(failed.into()),
        }
    }
    let request = choose(ctx, &space, waiting, args.fingerprint.as_deref())?;
    let place = Place::read(&store, &known, &space)?;
    let offer = Offer {
        data: &request.data,
        origin: &m.space_in(&space),
        has_repository: true,
    };
    let answers = Answers {
        fingerprint: args.fingerprint.as_deref(),
        yes: args.yes,
    };
    add::add(ctx, &store, &gpg, &place, &offer, &answers)
}

/// Those who ask to read first, then those whose key is to be checked.
fn at_the_door(store: &Store, known: &KnownKeys, space: &str) -> Result<Vec<Request>, Failure> {
    let door = door(store, known, space)?;
    let mut waiting = door.requests;
    waiting.extend(door.to_check);
    Ok(waiting)
}

/// The one to look at now.
fn choose(
    ctx: &Ctx,
    space: &str,
    mut waiting: Vec<Request>,
    fingerprint: Option<&str>,
) -> Result<Request, Failure> {
    let m = &ctx.m;
    if waiting.is_empty() {
        return Err(Failure::Message {
            text: m.space_nobody_asks(space),
            detail: Some(m.space_how_to_ask().to_string()),
            exit: Exit::NotFound,
        });
    }
    if waiting.len() == 1 {
        // If the fingerprint is another one, the check says so.
        return Ok(waiting.remove(0));
    }
    if let Some(told) = fingerprint {
        let told = add::plain(told);
        let index = waiting
            .iter()
            .position(|request| request.key.fingerprint == told);
        return match index {
            Some(index) => Ok(waiting.remove(index)),
            // A short identifier can be imitated: only the whole counts.
            None if waiting
                .iter()
                .any(|request| request.key.fingerprint.ends_with(&told)) =>
            {
                Err(Failure::Usage(m.share_fingerprint_too_short(
                    waiting[0].key.fingerprint.len(),
                )))
            }
            None => Err(Failure::Message {
                text: m.space_no_such_key(space),
                detail: Some(m.share_fingerprint_differs_why().to_string()),
                exit: Exit::Key,
            }),
        };
    }
    let names: Vec<String> = waiting
        .iter()
        .map(|request| clean(request.key.name()))
        .collect();
    if !ctx.can_ask() {
        return Err(Failure::Message {
            text: m.space_several_ask(space, &names),
            detail: Some(m.share_give_the_fingerprint()),
            exit: Exit::Usage,
        });
    }
    ctx.err
        .line(Line::new().text(m.space_several_ask(space, &names)));
    ctx.err.blank();
    let width = names.iter().map(|name| name.width()).max().unwrap_or(0);
    for (index, (request, name)) in waiting.iter().zip(&names).enumerate() {
        ctx.err.line(
            Line::new()
                .dim(format!("  {}  ", index + 1))
                .strong(pad_right(name, width + 2))
                .dim(spoken(&request.key.fingerprint)),
        );
    }
    ctx.err.blank();
    let number = question::ask_number(ctx, m.space_which_person(), waiting.len())?;
    ctx.err.blank();
    Ok(waiting.remove(number - 1))
}
