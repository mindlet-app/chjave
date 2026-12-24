//! Where each space stands: how many entries, which repository, what is
//! left to send, who is at the door. `chjave status` says a part of it too.

use std::thread;

use chjave_core::git::SyncStatus;
use chjave_core::gpg::{Gpg, Key};
use chjave_core::share::{self, Request};
use chjave_core::store::Store;
use serde::Serialize;
use unicode_width::UnicodeWidthStr;

use crate::commands::{DOT, places};
use crate::context::Ctx;
use crate::history::remote_label;
use crate::style::{Line, Role, pad_right};

/// The state of a space. The first one is the store itself, "".
pub struct State {
    pub folder: String,
    /// Those of the store do not count the ones of the other spaces.
    pub entries: usize,
    pub sync: SyncStatus,
}

/// Reads them all. No network: what is known of a remote is what the last
/// sync learned.
pub fn all(store: &Store) -> chjave_core::Result<Vec<State>> {
    let spaces = store.spaces()?;
    // Git takes a few milliseconds each time: they are asked together.
    let statuses: Vec<chjave_core::Result<SyncStatus>> = thread::scope(|scope| {
        let asked: Vec<_> = spaces
            .iter()
            .map(|space| scope.spawn(|| space.repository.status()))
            .collect();
        asked
            .into_iter()
            .map(|status| status.join().unwrap_or_else(|_| Ok(SyncStatus::default())))
            .collect()
    });
    let mut states = Vec::new();
    for (space, sync) in spaces.into_iter().zip(statuses) {
        states.push(State {
            folder: space.folder,
            entries: 0,
            sync: sync?,
        });
    }
    for entry in store.entries()? {
        let is_inside = |state: &State| {
            entry
                .path
                .strip_prefix(&state.folder)
                .is_some_and(|rest| rest.starts_with('/'))
        };
        let index = states.iter().skip(1).position(is_inside);
        states[index.map_or(0, |index| index + 1)].entries += 1;
    }
    Ok(states)
}

#[derive(Serialize)]
pub struct StateJson {
    /// "/" for the store itself.
    folder: String,
    entries: usize,
    /// `null` when it is on this machine only.
    remote: Option<String>,
    branch: Option<String>,
    ahead: u32,
    behind: u32,
    uncommitted: u32,
    last_sync: Option<String>,
}

impl StateJson {
    pub fn of(ctx: &Ctx, state: &State) -> Self {
        Self {
            folder: places::word(&state.folder).to_string(),
            entries: state.entries,
            remote: state.sync.remote_url.clone(),
            branch: state.sync.branch.clone(),
            ahead: state.sync.ahead,
            behind: state.sync.behind,
            uncommitted: state.sync.uncommitted,
            last_sync: state.sync.last_sync.map(|date| ctx.clock.iso(date)),
        }
    }
}

/// One line per space: its name, how many entries, where, and how it stands
/// against there.
pub fn lines(ctx: &Ctx, states: &[State]) -> Vec<Line> {
    let m = &ctx.m;
    let rows: Vec<(&str, String, Line)> = states
        .iter()
        .map(|state| {
            let (name, place) = if state.folder.is_empty() {
                (m.space_personal(), remote(ctx, &state.sync))
            } else if state.sync.remote_url.is_none() {
                let here_only = Line::new().dim(m.space_here_only());
                (state.folder.as_str(), here_only)
            } else {
                (state.folder.as_str(), remote(ctx, &state.sync))
            };
            (name, m.entries(state.entries), place)
        })
        .collect();
    let names = rows.iter().map(|row| row.0.width()).max().unwrap_or(0);
    let entries = rows.iter().map(|row| row.1.width()).max().unwrap_or(0);
    let places = rows.iter().map(|row| row.2.width()).max().unwrap_or(0);
    rows.into_iter()
        .zip(states)
        .map(|((name, count, place), state)| {
            let name = pad_right(name, names + 3);
            let line = Line::new().text("  ");
            // The store itself has a word, not a name one can type.
            let line = if state.folder.is_empty() {
                line.dim(name)
            } else {
                line.strong(name)
            };
            let line = line.dim(pad_right(&count, entries + 3));
            if state.sync.upstream.is_none() {
                return line.join(place);
            }
            let gap = places + 3 - place.width();
            line.join(place)
                .text(" ".repeat(gap))
                .join(against(ctx, &state.sync, |when| when.to_string()))
        })
        .collect()
}

/// Where a repository is, or that there is none.
pub fn remote(ctx: &Ctx, sync: &SyncStatus) -> Line {
    let m = &ctx.m;
    match &sync.remote_url {
        _ if !sync.is_repository => Line::new().dim(m.status_no_repository()),
        None => Line::new().dim(m.status_no_remote()),
        Some(url) => Line::new().text(remote_label(url)),
    }
}

/// Where a repository stands against its remote. The accent marks what is
/// about to leave.
pub fn sync(ctx: &Ctx, sync: &SyncStatus) -> Line {
    against(ctx, sync, |when| ctx.m.last_sync(when))
}

/// `sync`, with the words around the date: a table has no room for them.
fn against(ctx: &Ctx, sync: &SyncStatus, said: impl Fn(&str) -> String) -> Line {
    let m = &ctx.m;
    let mut line = Line::new();
    if sync.ahead > 0 {
        line = line.push(Role::Good, format!(" {} ", m.to_send(sync.ahead as usize)));
    }
    if sync.behind > 0 {
        let gap = if sync.ahead > 0 { DOT } else { "" };
        line = line.text(format!("{gap}{}", m.to_receive(sync.behind as usize)));
    }
    if sync.ahead == 0 && sync.behind == 0 {
        line = line.text(m.status_up_to_date());
    }
    if let Some(last) = sync.last_sync {
        let when = ctx.clock.moment(m, last);
        line = line.dim(format!("{DOT}{}", said(&when)));
    }
    if sync.uncommitted > 0 {
        line = line.dim(format!("{DOT}{}", m.uncommitted(sync.uncommitted as usize)));
    }
    line
}

/// Who is at the door of a space: the keys it carries, and what each waits
/// for.
#[derive(Default)]
pub struct Door {
    /// People who joined and ask to read.
    pub requests: Vec<Request>,
    /// People who already read, whose key was never checked here: nothing
    /// can be written for them yet.
    pub to_check: Vec<Request>,
    /// Your own key, when you are the one who waits.
    pub yours_waiting: Option<Key>,
}

impl Door {
    pub fn of(store: &Store, gpg: &Gpg, folder: &str) -> chjave_core::Result<Self> {
        let (mine, requests): (Vec<_>, Vec<_>) = share::requests(store, gpg, folder)?
            .into_iter()
            .partition(|request| gpg.has_secret_key(&request.key.fingerprint));
        Ok(Self {
            requests,
            to_check: share::to_check(store, gpg, folder)?,
            yours_waiting: mine.into_iter().next().map(|request| request.key),
        })
    }
}
