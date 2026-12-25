//! `chjave rm`: delete an entry, or a whole folder with `-r`.
//!
//! What goes, and for whom, is said before. So is the truth about Git: the
//! last version stays in the history, which lets the entry come back, and
//! also means that deleting does not protect a password that leaked.
//!
//! The graver it is, the harder it is to confirm by accident: an entry
//! asks for a yes, a folder asks for its name. Nothing is decrypted.

use chjave_core::Error;
use chjave_core::dev::quote;
use chjave_core::keys::KnownKeys;
use chjave_core::store::Store;
use clap::Args;
use serde::Serialize;

use super::sync::send_after_change;
use super::{DOT, places, question};
use crate::context::{Ctx, change_usage};
use crate::exit::{Exit, Failure, Outcome};
use crate::readers;
use crate::style::{Line, pad_right};

const LABELS: usize = 15;
/// How many names an error lists: enough to recognise the folder.
const NAMES_IN_ERROR: usize = 5;

#[derive(Args, Debug)]
pub struct RmArgs {
    #[arg(value_name = "PATH")]
    pub path: String,

    #[arg(short, long)]
    pub recursive: bool,

    #[arg(short, long)]
    pub yes: bool,
}

#[derive(Serialize)]
struct Report<'a> {
    deleted: &'a [String],
    sent: bool,
}

pub fn run(ctx: &Ctx, args: &RmArgs) -> Outcome {
    let store = ctx.store()?;
    let path = args.path.trim_matches('/');
    if path.is_empty() {
        // "/" is the whole store: never something to delete.
        return Err(Error::InvalidName {
            path: args.path.clone(),
        }
        .into());
    }
    let is_folder = places::is_folder(&store, path)
        && (args.path.ends_with('/') || args.recursive || !store.contains(path));
    if is_folder {
        folder(ctx, &store, path, args)
    } else {
        entry(ctx, &store, path, args)
    }
}

fn entry(ctx: &Ctx, store: &Store, path: &str, args: &RmArgs) -> Outcome {
    let m = &ctx.m;
    if !store.contains(path) {
        return Err(Error::EntryNotFound {
            path: path.to_string(),
        }
        .into());
    }
    if !args.yes {
        let others = readers::others(store, &KnownKeys::of_gnupg(), path);
        ctx.err
            .line(Line::warn().strong(m.rm_will_delete(path, &others)));
        ctx.err.blank();
        let last = store
            .versions(path)
            .ok()
            .and_then(|versions| versions.into_iter().next());
        if let Some(version) = last {
            let date = ctx.clock.full_date(m, version.commit.date);
            ctx.err.line(
                Line::more()
                    .dim(pad_right(m.label_modified(), LABELS))
                    .text(m.date_by(&date, &version.commit.author)),
            );
            ctx.err.blank();
            ctx.err.line(Line::more().text(m.rm_history_keeps()));
            ctx.err
                .line(Line::more().strong(format!("  chjave restore {}", quote(path))));
            ctx.err.line(Line::more().dim(m.rm_if_it_leaked()));
        } else {
            ctx.err.line(Line::more().strong(m.rm_no_way_back()));
        }
    }
    if !question::confirm(ctx, &m.rm_question(path), args.yes)? {
        return Ok(Exit::Error);
    }
    store.remove(path)?;
    done(ctx, store, &[path.to_string()], &m.rm_done(path), "", args)
}

fn folder(ctx: &Ctx, store: &Store, path: &str, args: &RmArgs) -> Outcome {
    let m = &ctx.m;
    // Deleting is for everybody, leaving is for this machine: a shared
    // folder is never deleted whole by a command that could mean either.
    let is_inside = |space: &String| space == path || space.starts_with(&format!("{path}/"));
    if let Some(space) = store.space_folders()?.into_iter().find(is_inside) {
        return Err(Failure::Message {
            text: m.rm_is_a_space(path, &space),
            detail: Some(format!(
                "{}chjave space leave {}",
                m.space_to_leave(),
                quote(&space)
            )),
            exit: Exit::Usage,
        });
    }
    let entries = places::entries_in(store, path)?;
    if !args.recursive {
        // Clear about what `-r` would take, before it is typed.
        let mut names: Vec<String> = entries.iter().take(NAMES_IN_ERROR).cloned().collect();
        if entries.len() > names.len() {
            names.push(m.and_others(entries.len() - names.len()));
        }
        return Err(Failure::Message {
            text: m.rm_is_a_folder(path, entries.len()),
            detail: Some(m.rm_needs_recursive(path, &names)),
            exit: Exit::Usage,
        });
    }

    // Said even with `--yes`: a script's log then names what went.
    let mut others: Vec<String> = Vec::new();
    let known = KnownKeys::of_gnupg();
    for entry in &entries {
        for name in readers::others(store, &known, entry) {
            if !others.contains(&name) {
                others.push(name);
            }
        }
    }
    ctx.err
        .line(Line::warn().strong(m.rm_will_delete_folder(path, entries.len(), &others)));
    ctx.err.blank();
    for entry in &entries {
        ctx.err.line(Line::more().text(entry.as_str()));
    }
    ctx.err.blank();
    if places::has_history(store, path) {
        ctx.err.line(Line::more().text(m.rm_history_keeps_all()));
        ctx.err
            .line(Line::more().strong(format!("  chjave restore {}", quote(path))));
    } else {
        ctx.err.line(Line::more().strong(m.rm_no_way_back()));
    }
    if !args.yes {
        if !ctx.can_ask() {
            return Err(Failure::Usage(m.needs_yes()));
        }
        ctx.err.blank();
        let typed = question::ask(ctx, &m.rm_type_the_name(path), "")?;
        if typed.trim().trim_matches('/') != path {
            ctx.err.line(Line::new().dim(m.nothing_changed()));
            return Ok(Exit::Error);
        }
    }
    let deleted = store.remove_folder(path)?;
    let details = format!("{DOT}{}", m.entries(deleted.len()));
    done(ctx, store, &deleted, &m.rm_done(path), &details, args)
}

/// Forgets the usage notes, sends the change, and says so.
fn done(
    ctx: &Ctx,
    store: &Store,
    deleted: &[String],
    title: &str,
    details: &str,
    args: &RmArgs,
) -> Outcome {
    change_usage(|usage| deleted.iter().for_each(|path| usage.forget(path)));
    let sending = send_after_change(ctx, store);
    if ctx.json {
        ctx.print_json(&Report {
            deleted,
            sent: sending.sent,
        });
    }
    let mut details = details.to_string();
    if sending.sent {
        details.push_str(&format!("{DOT}{}", ctx.m.word_sent()));
    }
    if !args.yes {
        ctx.err.blank();
    }
    ctx.err.line(Line::ok().strong(title).dim(details));
    if let Some(warning) = sending.warning {
        ctx.err.line(warning);
    }
    Ok(Exit::Ok)
}
