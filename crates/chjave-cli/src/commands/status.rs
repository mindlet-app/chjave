//! `chjave status`: the store, the key, the remote, the sync, at a glance.
//!
//! No network is used: what is shown about the remote is what the last
//! sync learned. Nothing is decrypted either: the keys to renew are those
//! this machine has already opened.

use std::path::Path;

use chjave_core::Error;
use chjave_core::dev::Day;
use chjave_core::health::{self, Health};
use chjave_core::usage::Due;
use serde::Serialize;

use super::DOT;
use super::show::expiry_line;
use super::sync::{CommitJson, change_lines};
use crate::context::{self, Ctx};
use crate::exit::{Exit, Outcome};
use crate::history::remote_label;
use crate::readers::{key_id, person_name};
use crate::style::{Line, Role, pad_right};

/// The width of the column of labels.
const LABELS: usize = 12;

/// How many keys to renew are listed. `--json` gives them all.
const DUE_SHOWN: usize = 5;

#[derive(Serialize)]
struct StatusJson {
    store: StoreJson,
    key: Option<KeyJson>,
    remote: Option<String>,
    branch: Option<String>,
    ahead: u32,
    behind: u32,
    uncommitted: u32,
    last_sync: Option<String>,
    unsent: Vec<CommitJson>,
    expiring: Vec<DueJson>,
}

#[derive(Serialize)]
struct DueJson {
    path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    env: Option<String>,
    expires: String,
    /// Negative once expired.
    days_left: i64,
}

#[derive(Serialize)]
struct StoreJson {
    path: String,
    entries: usize,
}

#[derive(Serialize)]
struct KeyJson {
    fingerprint: String,
    user_id: String,
}

pub fn run(ctx: &Ctx) -> Outcome {
    let store = ctx.store()?;
    let health = health::inspect(store.root());
    let unsent = match store.repository() {
        Ok(repository) => repository.unsent().unwrap_or_default(),
        Err(Error::GitMissing) => Vec::new(),
        Err(error) => return Err(error.into()),
    };
    let today = Day::from_unix(context::now());
    let due = context::load_usage().due(&store.entries()?, today);

    if ctx.json {
        ctx.print_json(&StatusJson {
            store: StoreJson {
                path: health.store_path.display().to_string(),
                entries: health.entry_count,
            },
            key: health.usable_keys.first().map(|key| KeyJson {
                fingerprint: key.fingerprint.clone(),
                user_id: key.user_id.clone(),
            }),
            remote: health.sync.remote_url.clone(),
            branch: health.sync.branch.clone(),
            ahead: health.sync.ahead,
            behind: health.sync.behind,
            uncommitted: health.sync.uncommitted,
            last_sync: health.sync.last_sync.map(|date| ctx.clock.iso(date)),
            unsent: CommitJson::list(&ctx.clock, &unsent),
            expiring: due
                .into_iter()
                .map(|due| DueJson {
                    days_left: due.expiry.days_left(),
                    path: due.path,
                    env: due.env,
                    expires: due.expires,
                })
                .collect(),
        });
        return Ok(Exit::Ok);
    }

    let m = &ctx.m;
    let out = &ctx.out;
    let row = |label: &str| Line::field(2, label, LABELS);

    out.line(
        row(m.label_store())
            .text(context::tilde(&health.store_path))
            .dim(format!("{DOT}{}", m.entries(health.entry_count))),
    );
    out.line(row(m.label_key()).join(key_line(ctx, &health)));
    out.line(row(m.label_remote()).join(remote_line(ctx, &health)));
    if health.sync.upstream.is_some() {
        out.line(row(m.label_sync()).join(sync_line(ctx, &health)));
    }

    if !unsent.is_empty() {
        out.blank();
        for line in change_lines(ctx, &unsent) {
            out.line(line);
        }
        out.blank();
        out.line(
            Line::new()
                .text("  ")
                .dim(format!("{} ", m.status_will_leave()))
                .text("chjave sync"),
        );
    }
    if !due.is_empty() {
        out.blank();
        for line in due_lines(ctx, &due) {
            out.line(line);
        }
    }
    Ok(Exit::Ok)
}

/// "2 keys expire soon", then each one with its date, the soonest first.
fn due_lines(ctx: &Ctx, due: &[Due]) -> Vec<Line> {
    let m = &ctx.m;
    // The last day still works: it is not called expired yet.
    let expired = due.iter().filter(|due| due.expiry.days_left() < 0).count();
    let mut lines = vec![Line::new().text("  ").dim(m.keys_due(expired, due.len()))];
    let shown = &due[..due.len().min(DUE_SHOWN)];
    let width = shown
        .iter()
        .map(|due| due.path.chars().count())
        .max()
        .unwrap_or(0);
    for due in shown {
        let path = Line::new()
            .text("    ")
            .text(pad_right(&due.path, width + 3));
        lines.push(expiry_line(ctx, path, &due.expires));
    }
    if due.len() > shown.len() {
        lines.push(
            Line::new()
                .text("    ")
                .dim(m.and_more(due.len() - shown.len())),
        );
    }
    lines
}

/// Which key opens the store: its short identifier and the name in it.
fn key_line(ctx: &Ctx, health: &Health) -> Line {
    let m = &ctx.m;
    match health.usable_keys.first() {
        Some(key) => Line::new()
            .text(key_id(&key.fingerprint))
            .dim(format!("{DOT}{}", person_name(&key.user_id))),
        None if health.gpg_program.is_none() => Line::new().strong(m.gpg_missing()),
        None => Line::new().strong(m.no_usable_key()),
    }
}

fn remote_line(ctx: &Ctx, health: &Health) -> Line {
    let m = &ctx.m;
    match &health.sync.remote_url {
        _ if !health.sync.is_repository => Line::new().dim(m.status_no_repository()),
        None => Line::new().dim(m.status_no_remote()),
        Some(url) => Line::new().text(remote_label(url)),
    }
}

/// Where the store stands against its remote. The accent marks what is about
/// to leave.
fn sync_line(ctx: &Ctx, health: &Health) -> Line {
    let m = &ctx.m;
    let sync = &health.sync;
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
        line = line.dim(format!("{DOT}{}", m.last_sync(&when)));
    }
    if sync.uncommitted > 0 {
        line = line.dim(format!("{DOT}{}", m.uncommitted(sync.uncommitted as usize)));
    }
    line
}

/// How many folders hold entries directly under the root of the store.
pub fn top_folders(root: &Path) -> usize {
    let Ok(store) = chjave_core::store::Store::open(root) else {
        return 0;
    };
    let mut tops: Vec<String> = store
        .folders()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|folder| folder.split('/').next().map(str::to_string))
        .collect();
    tops.sort();
    tops.dedup();
    tops.len()
}
