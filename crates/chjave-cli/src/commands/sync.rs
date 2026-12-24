//! `chjave sync`: receive, then send, then say what happened.
//!
//! Where `pass` commits but does not push, Chjave does both. What is shown
//! is entries and people, not Git messages. The same exchange is tried by
//! itself after every change (see [`send_after_change`]); without network
//! that is a one-line warning, never a failure.

use std::io::{self, Write};
use std::time::Instant;

use chjave_core::Error;
use chjave_core::git::SyncReport;
use chjave_core::space::{self, Event};
use chjave_core::store::Store;
use serde::Serialize;

use super::log::{describe, subject};
use super::{DOT, places};
use crate::context::{Ctx, load_usage};
use crate::dates::Clock;
use crate::exit::{Exit, Failure, Outcome};
use crate::history::{Kind, remote_host, remote_label};
use crate::style::{Line, Paint, pad_right};

/// A change of the history, for `--json`.
#[derive(Serialize)]
pub struct CommitJson {
    id: String,
    author: String,
    date: String,
    /// The space it was made in, "/" for the store itself: the message
    /// names things as this space knows them.
    space: String,
    message: String,
}

impl CommitJson {
    pub fn list(clock: &Clock, events: &[Event]) -> Vec<Self> {
        events
            .iter()
            .map(|event| Self {
                id: event.commit.id.clone(),
                author: event.commit.author.clone(),
                date: clock.iso(event.commit.date),
                space: places::word(&event.space).to_string(),
                message: event.commit.message.clone(),
            })
            .collect()
    }
}

#[derive(Serialize)]
struct ReportJson {
    received: Vec<CommitJson>,
    sent: Vec<CommitJson>,
}

pub fn run(ctx: &Ctx) -> Outcome {
    let m = &ctx.m;
    let store = ctx.store()?;
    let remotes: Vec<String> = store
        .space_statuses()?
        .into_iter()
        .filter_map(|(_, status)| status.remote_url)
        .map(|url| remote_label(&url))
        .collect();
    let remote = match remotes.as_slice() {
        [] => None,
        [one] => Some(one.clone()),
        several => Some(m.repositories(several.len())),
    };

    // Said at once, so that the terminal never looks frozen while the
    // network answers. Erased as soon as the exchange is over.
    let waiting = ctx.err.is_terminal() && ctx.err.paint() != Paint::Nothing && !ctx.json;
    if waiting && let Some(remote) = &remote {
        ctx.err.prompt(Line::new().dim(m.connecting(remote)));
    }
    let started = Instant::now();
    let result = sync_all(&store);
    if waiting {
        // Back to the start of the line, then erase it.
        let _ = write!(io::stderr(), "\r\x1b[2K");
    }
    let report = result?;
    let took = started.elapsed().as_secs_f64();

    if ctx.json {
        ctx.print_json(&ReportJson {
            received: CommitJson::list(&ctx.clock, &report.received),
            sent: CommitJson::list(&ctx.clock, &report.sent),
        });
        return Ok(Exit::Ok);
    }

    let heading = |label: String| Line::new().text("  ").strong(pad_right(&label, 12));
    if !report.received.is_empty() {
        let mut authors: Vec<&str> = Vec::new();
        for event in &report.received {
            if !authors.contains(&event.commit.author.as_str()) {
                authors.push(&event.commit.author);
            }
        }
        ctx.out
            .line(heading(m.received()).text(m.changes_from(report.received.len(), &authors)));
        for line in change_lines(ctx, &report.received) {
            ctx.out.line(line);
        }
    }
    if !report.sent.is_empty() {
        ctx.out
            .line(heading(m.sent()).text(m.changes(report.sent.len())));
        for line in change_lines(ctx, &report.sent) {
            ctx.out.line(line);
        }
    }
    if !report.received.is_empty() || !report.sent.is_empty() {
        ctx.out.blank();
    }

    let mut details = format!("{DOT}{}", m.entries(store.entries()?.len()));
    if let Some(remote) = remote {
        details.push_str(&format!("{DOT}{remote}"));
    }
    details.push_str(&format!("{DOT}{}", m.took(took)));
    ctx.err.line(Line::ok().strong(m.up_to_date()).dim(details));
    Ok(Exit::Ok)
}

/// What a sync did, in every space, the newest first.
#[derive(Debug, Default)]
pub struct Synced {
    pub received: Vec<Event>,
    pub sent: Vec<Event>,
}

/// Why a space could not be exchanged with its remote.
#[derive(Debug)]
pub struct NotSynced {
    /// Those that failed, "" for the store itself. The error is the one of
    /// the first.
    pub spaces: Vec<String>,
    pub error: Error,
    /// True when others went through.
    pub is_partial: bool,
}

impl From<NotSynced> for Failure {
    fn from(failed: NotSynced) -> Self {
        // A store that shares nothing has one repository: no need to name it.
        if failed.is_partial || failed.spaces.iter().any(|space| !space.is_empty()) {
            Failure::InSpaces(failed)
        } else {
            Failure::Core(failed.error)
        }
    }
}

impl From<Error> for NotSynced {
    fn from(error: Error) -> Self {
        Self {
            spaces: vec![String::new()],
            error,
            is_partial: false,
        }
    }
}

/// Exchanges every space with its remote, and tells it as one answer. One
/// that fails does not keep the others waiting, but it is what is said.
pub fn sync_all(store: &Store) -> Result<Synced, NotSynced> {
    let results = store.sync()?;
    if results.is_empty() {
        return Err(match store.repository()?.exists() {
            true => Error::NoRemote,
            false => Error::NotARepository,
        }
        .into());
    }
    gather(store, results)
}

/// The same for one space alone, "" for the store itself.
pub fn sync_space(store: &Store, folder: &str) -> Result<Synced, NotSynced> {
    let result = store.space_of(folder)?.repository.sync();
    gather(store, vec![(folder.to_string(), result)])
}

fn gather(
    store: &Store,
    results: Vec<(String, chjave_core::Result<SyncReport>)>,
) -> Result<Synced, NotSynced> {
    let received = space::received(&results);
    if !received.is_empty() {
        // What is known of an entry follows its new name.
        let mut usage = load_usage();
        usage.follow(&received, |path| store.contains(path));
        let _ = usage.save();
    }
    let count = results.len();
    let mut sent = Vec::new();
    let mut failed = Vec::new();
    let mut first = None;
    for (space, result) in results {
        match result {
            Ok(report) => sent.extend(report.sent.into_iter().map(|commit| Event {
                space: space.clone(),
                commit,
            })),
            Err(error) => {
                failed.push(space);
                first.get_or_insert(error);
            }
        }
    }
    if let Some(error) = first {
        return Err(NotSynced {
            is_partial: failed.len() < count,
            spaces: failed,
            error,
        });
    }
    let mut synced = Synced { received, sent };
    for events in [&mut synced.received, &mut synced.sent] {
        events.sort_by_key(|event| std::cmp::Reverse(event.commit.date));
    }
    Ok(synced)
}

/// One line per change: which entry, what happened, when. Git lists the
/// newest change first; a person reads them in the order they happened.
pub fn change_lines(ctx: &Ctx, events: &[Event]) -> Vec<Line> {
    let m = &ctx.m;
    events
        .iter()
        .rev()
        .map(|event| {
            let change = event.change();
            let when = ctx.clock.moment(m, event.commit.date);
            let what = match change.kind {
                // With a name: who joined, who reads it now.
                Kind::Shared | Kind::Unshared | Kind::Joined => {
                    describe(m, &change, &event.commit.message)
                }
                kind => m.change_kind(kind).to_string(),
            };
            let line = Line::new().text(" ".repeat(14));
            match subject(m, &change) {
                // The message is all there is.
                empty if empty.is_empty() => {
                    let message = describe(m, &change, &event.commit.message);
                    line.text(format!("{message}  ")).dim(when)
                }
                subject => line
                    .text(pad_right(&subject, 26))
                    .dim(pad_right(&format!("{what}  "), 10))
                    .dim(when),
            }
        })
        .collect()
}

/// What happened to a change that was just made.
pub struct Sending {
    /// True when the change reached the remote.
    pub sent: bool,
    /// What to tell the person when it did not, if it deserves a line.
    pub warning: Option<Line>,
}

/// Tries to sync right after a change. The change itself is already safe
/// in the store, so nothing here can fail the command: at worst there is
/// one line of warning (mockup 25).
pub fn send_after_change(ctx: &Ctx, store: &Store) -> Sending {
    told(ctx, store, sync_all(store))
}

/// Says how a sync went, after a change.
pub fn told(ctx: &Ctx, store: &Store, result: Result<Synced, NotSynced>) -> Sending {
    let m = &ctx.m;
    let later = |reason: String| {
        let pending = store.unsent().map_or(0, |events| events.len());
        Sending {
            sent: false,
            warning: Some(
                Line::warn()
                    .text(format!("{reason} "))
                    .strong(m.to_send_sentence(pending)),
            ),
        }
    };
    let failed = match result {
        // A shared folder without a remote keeps its changes here.
        Ok(synced) => {
            return Sending {
                sent: !synced.sent.is_empty(),
                warning: None,
            };
        }
        Err(failed) => failed,
    };
    match failed.error {
        // A store without Git or without a remote is a choice, not a
        // problem: say nothing.
        Error::NotARepository | Error::NoRemote | Error::GitMissing => Sending::quiet(),
        Error::Offline => {
            let url = store
                .space_of(&failed.spaces[0])
                .and_then(|space| space.repository.status())
                .ok()
                .and_then(|status| status.remote_url)
                .unwrap_or_default();
            let host = remote_host(&url).unwrap_or_else(|| remote_label(&url));
            later(m.not_sent_offline(&host))
        }
        Error::Conflict => later(m.not_sent_conflict()),
        _ => later(m.not_sent_other()),
    }
}

impl Sending {
    fn quiet() -> Self {
        Self {
            sent: false,
            warning: None,
        }
    }
}
