//! `chjave sync`: receive, then send, then say what happened.
//!
//! Where `pass` commits but does not push, Chjave does both. What is shown
//! is entries and people, not Git messages. The same exchange is tried by
//! itself after every change (see [`send_after_change`]); without network
//! that is a one-line warning, never a failure.

use std::io::{self, Write};
use std::time::Instant;

use chjave_core::git::{Commit, SyncReport};
use chjave_core::store::Store;
use chjave_core::{Error, space};
use serde::Serialize;

use super::DOT;
use crate::context::{Ctx, load_usage};
use crate::dates::Clock;
use crate::exit::{Exit, Outcome};
use crate::history::{Change, Kind, remote_host, remote_label};
use crate::style::{Line, Paint, pad_right};

/// A change of the history, for `--json`.
#[derive(Serialize)]
pub struct CommitJson {
    id: String,
    author: String,
    date: String,
    message: String,
}

impl CommitJson {
    pub fn list(clock: &Clock, commits: &[Commit]) -> Vec<Self> {
        commits
            .iter()
            .map(|commit| Self {
                id: commit.id.clone(),
                author: commit.author.clone(),
                date: clock.iso(commit.date),
                message: commit.message.clone(),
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
    let repository = store.repository()?;
    let remote = repository
        .status()?
        .remote_url
        .map(|url| remote_label(&url));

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
        for commit in &report.received {
            if !authors.contains(&commit.author.as_str()) {
                authors.push(&commit.author);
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

/// Exchanges every space with its remote, and tells it as one answer. One
/// that fails does not keep the others waiting, but it is what is said.
pub fn sync_all(store: &Store) -> chjave_core::Result<SyncReport> {
    let results = store.sync()?;
    if results.is_empty() {
        return Err(match store.repository()?.exists() {
            true => Error::NoRemote,
            false => Error::NotARepository,
        });
    }
    let received = space::received(&results);
    if !received.is_empty() {
        // What is known of an entry follows its new name.
        let mut usage = load_usage();
        usage.follow(&received, |path| store.contains(path));
        let _ = usage.save();
    }
    let mut whole = SyncReport::default();
    let mut failure = None;
    for (_, result) in results {
        match result {
            Ok(report) => {
                whole.received.extend(report.received);
                whole.sent.extend(report.sent);
            }
            Err(error) => {
                failure.get_or_insert(error);
            }
        }
    }
    match failure {
        Some(error) => Err(error),
        None => Ok(whole),
    }
}

/// One line per change: which entry, what happened, when. Git lists the
/// newest change first; a person reads them in the order they happened.
pub fn change_lines(ctx: &Ctx, commits: &[Commit]) -> Vec<Line> {
    let m = &ctx.m;
    commits
        .iter()
        .rev()
        .map(|commit| {
            let change = Change::read(commit);
            let when = ctx.clock.moment(m, change.date);
            let line = Line::new().text(" ".repeat(14));
            match change.kind {
                Kind::Other => line.text(format!("{}  ", change.subject)).dim(when),
                kind => line
                    .text(pad_right(&change.subject, 26))
                    .dim(pad_right(m.change_kind(kind), 10))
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
    let m = &ctx.m;
    let Ok(repository) = store.repository() else {
        return Sending::quiet();
    };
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
    match sync_all(store) {
        Ok(_) => Sending {
            sent: true,
            warning: None,
        },
        // A store without Git or without a remote is a choice, not a
        // problem: say nothing.
        Err(Error::NotARepository | Error::NoRemote) => Sending::quiet(),
        Err(Error::Offline) => {
            let url = repository
                .status()
                .ok()
                .and_then(|status| status.remote_url)
                .unwrap_or_default();
            let host = remote_host(&url).unwrap_or_else(|| remote_label(&url));
            later(m.not_sent_offline(&host))
        }
        Err(Error::Conflict) => later(m.not_sent_conflict()),
        Err(_) => later(m.not_sent_other()),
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
