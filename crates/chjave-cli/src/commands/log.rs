//! `chjave log`: what happened, when, by whom.
//!
//! To one entry: its versions, numbered from the first, under every name it
//! had. To a folder or the whole store: the changes, newest first. Which
//! fields changed is said, never their values: it all comes from the
//! messages of the commits, and nothing is decrypted.
//!
//! A shared folder keeps its own history: the changes of every space are
//! put together, each under the full name of what it touched.

use chjave_core::change::Change;
use chjave_core::dev::quote;
use chjave_core::git::Commit;
use chjave_core::space::Event;
use chjave_core::store::{Gone, Store, Version};
use clap::Args;
use serde::Serialize;
use unicode_width::UnicodeWidthStr;

use super::{DOT, places};
use crate::context::Ctx;
use crate::exit::{Exit, Failure, Outcome};
use crate::history::Kind;
use crate::messages::Messages;
use crate::style::{Line, Role, clean, cut, pad_right};

/// How many changes a folder or the store shows, unless told otherwise.
const CHANGES: usize = 20;
/// The widest a name can be in its column.
const NAME_COLUMN: usize = 40;
/// The widest a change can be before the columns stop lining up.
const CHANGE_COLUMN: usize = 60;
/// The characters of a commit that are shown: enough to find it again.
const SHORT_ID: usize = 7;

#[derive(Args, Debug)]
pub struct LogArgs {
    #[arg(value_name = "PATH")]
    pub path: Option<String>,

    #[arg(short = 'n', long, value_name = "N", value_parser = clap::value_parser!(u32).range(1..))]
    pub limit: Option<u32>,
}

/// One change, for `--json`. The words of `action` are English everywhere.
#[derive(Serialize)]
struct ChangeJson {
    #[serde(skip_serializing_if = "Option::is_none")]
    version: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    current: Option<bool>,
    id: String,
    date: String,
    author: String,
    /// The space whose history holds it: "/" for the store itself.
    space: String,
    action: &'static str,
    /// The entry or the folder; `null` when only the message is known.
    path: Option<String>,
    /// The name before a move, or the person a folder was shared with.
    #[serde(skip_serializing_if = "Option::is_none")]
    from: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    person: Option<String>,
    fields: Vec<String>,
    message: String,
}

#[derive(Serialize)]
struct EntryJson {
    path: String,
    versions: Vec<ChangeJson>,
    /// How it went, when it is no longer there.
    deleted: Option<ChangeJson>,
}

#[derive(Serialize)]
struct StoreJson {
    /// The folder; `null` for the whole store.
    path: Option<String>,
    changes: Vec<ChangeJson>,
}

pub fn run(ctx: &Ctx, args: &LogArgs) -> Outcome {
    let store = ctx.store()?;
    needs_history(ctx, &store)?;
    let typed = args.path.as_deref().unwrap_or_default();
    let path = typed.trim_matches('/');
    let limit = args.limit.map(|limit| limit as usize);
    if path.is_empty() {
        return changes(ctx, &store, None, limit);
    }
    let is_folder = places::is_folder(&store, path);
    if is_folder && (typed.ends_with('/') || !store.contains(path)) {
        return changes(ctx, &store, Some(path), limit);
    }
    let versions = store.past(path)?;
    if versions.is_empty() && !store.contains(path) {
        // Neither an entry nor a folder: perhaps a folder that is gone.
        return match changes(ctx, &store, Some(path), limit) {
            Ok(exit) => Ok(exit),
            Err(_) => Err(chjave_core::Error::EntryNotFound {
                path: path.to_string(),
            }
            .into()),
        };
    }
    entry(ctx, &store, path, &versions, limit)
}

/// Without Git there is no past to read.
pub fn needs_history(ctx: &Ctx, store: &Store) -> Result<(), Failure> {
    if store
        .spaces()?
        .iter()
        .any(|space| space.repository.exists())
    {
        return Ok(());
    }
    Err(Failure::with_detail(
        ctx.m.log_no_history(),
        ctx.m.log_no_history_why(),
    ))
}

// ------------------------------------------------------------ one entry

fn entry(
    ctx: &Ctx,
    store: &Store,
    path: &str,
    versions: &[Version],
    limit: Option<usize>,
) -> Outcome {
    let m = &ctx.m;
    let gone = store.gone(path)?;
    if let Some(Gone::Moved { to, .. }) = &gone {
        return Err(Failure::Message {
            text: m.log_moved(path, to),
            detail: Some(format!("{}chjave log {}", m.log_its_history(), quote(to))),
            exit: Exit::NotFound,
        });
    }
    let deleted = match gone {
        Some(Gone::Removed(commit)) => Some(Event {
            space: store.space_of(path)?.folder,
            commit,
        }),
        _ => None,
    };
    let shown = limit.unwrap_or(versions.len()).min(versions.len());

    if ctx.json {
        let deleted = deleted.map(|event| ChangeJson {
            path: Some(path.to_string()),
            ..json(ctx, &event.space, &event.commit, event.change_about(path))
        });
        let is_there = deleted.is_none();
        ctx.print_json(&EntryJson {
            path: path.to_string(),
            versions: versions[..shown]
                .iter()
                .enumerate()
                .map(|(index, version)| ChangeJson {
                    version: Some(versions.len() - index),
                    current: Some(is_there && index == 0),
                    path: Some(version.path.clone()),
                    ..json(ctx, &version.space, &version.commit, version.change())
                })
                .collect(),
            deleted,
        });
        return Ok(Exit::Ok);
    }

    ctx.out.line(
        Line::new()
            .strong(path)
            .dim(format!("{DOT}{}", m.log_versions(versions.len()))),
    );
    ctx.out.blank();
    if let Some(event) = &deleted {
        let what = describe(m, &event.change_about(path), &event.commit.message);
        let mut told = told(m, versions);
        told.push((&event.commit, what.clone()));
        ctx.out.line(
            Line::new()
                .text("  ")
                .dim(pad_right("—", NUMBER_COLUMN))
                .join(Widths::of(ctx, &told).row(ctx, &event.commit, &what))
                .push(Role::Bad, m.log_deleted_mark()),
        );
    }
    let rows = version_rows(ctx, versions, deleted.is_none());
    for row in rows.into_iter().take(shown) {
        ctx.out.line(row);
    }
    if shown < versions.len() {
        ctx.out.line(older(ctx, path, versions.len()));
    }
    if deleted.is_some() {
        ctx.err.blank();
        ctx.err.line(
            Line::new()
                .text("  ")
                .dim(m.log_to_bring_back())
                .text(format!("chjave restore {}", quote(path))),
        );
    } else if versions.len() > 1 {
        ctx.err.blank();
        ctx.err
            .line(Line::new().text("  ").dim(m.log_to_go_back()).text(format!(
                "chjave restore {} --to v{}",
                quote(path),
                versions.len() - 1
            )));
    }
    Ok(Exit::Ok)
}

const NUMBER_COLUMN: usize = 5;

/// One row per version, newest first: "v4  Nov 12 09:14  Ada  edited:
/// password  a3f9c1e". The same rows are what `chjave restore` chooses in.
pub fn version_rows(ctx: &Ctx, versions: &[Version], is_there: bool) -> Vec<Line> {
    let told = told(&ctx.m, versions);
    let widths = Widths::of(ctx, &told);
    told.iter()
        .enumerate()
        .map(|(index, (commit, what))| {
            let number = format!("v{}", versions.len() - index);
            let row = Line::new()
                .text("  ")
                .strong(pad_right(&number, NUMBER_COLUMN))
                .join(widths.row(ctx, commit, what));
            if index == 0 && is_there {
                row.push(Role::Good, ctx.m.log_current_mark())
            } else {
                row
            }
        })
        .collect()
}

/// What made each version, in words.
fn told<'a>(m: &Messages, versions: &'a [Version]) -> Vec<(&'a Commit, String)> {
    versions
        .iter()
        .map(|version| {
            let commit = &version.commit;
            (commit, describe(m, &version.change(), &commit.message))
        })
        .collect()
}

/// The widths of the columns, so that they line up.
struct Widths {
    when: usize,
    who: usize,
    what: usize,
}

impl Widths {
    fn of(ctx: &Ctx, told: &[(&Commit, String)]) -> Self {
        let mut widths = Self {
            when: 0,
            who: 0,
            what: 0,
        };
        for (commit, what) in told {
            widths.when = widths
                .when
                .max(ctx.clock.moment(&ctx.m, commit.date).width());
            widths.who = widths.who.max(clean(&commit.author).width());
            widths.what = widths.what.max(what.width());
        }
        widths.who = widths.who.min(NAME_COLUMN / 2);
        widths.what = widths.what.min(CHANGE_COLUMN);
        widths
    }

    fn row(&self, ctx: &Ctx, commit: &Commit, what: &str) -> Line {
        let when = ctx.clock.moment(&ctx.m, commit.date);
        Line::new()
            .text(pad_right(&when, self.when + 2))
            .text(pad_right(
                &cut(&clean(&commit.author), self.who),
                self.who + 2,
            ))
            .text(pad_right(what, self.what))
            .text("  ")
            .dim(format!("{}  ", short(&commit.id)))
    }
}

pub fn short(id: &str) -> &str {
    id.get(..SHORT_ID).unwrap_or(id)
}

// ------------------------------------------------------------ a folder, or all of it

fn changes(ctx: &Ctx, store: &Store, folder: Option<&str>, limit: Option<usize>) -> Outcome {
    let m = &ctx.m;
    let limit = limit.unwrap_or(CHANGES);
    // One more than asked, to know whether there are others.
    let mut events = store.history(limit + 1, folder)?;
    if events.is_empty()
        && let Some(folder) = folder
    {
        return Err(Failure::not_found(m.no_such_folder(folder)));
    }
    let has_more = events.len() > limit;
    events.truncate(limit);
    let names = Spaced::of(store)?;

    if ctx.json {
        ctx.print_json(&StoreJson {
            path: folder.map(str::to_string),
            changes: events
                .iter()
                .map(|event| json(ctx, &event.space, &event.commit, names.read(event)))
                .collect(),
        });
        return Ok(Exit::Ok);
    }
    if events.is_empty() {
        ctx.err.line(Line::mark("·").text(m.log_nothing_yet()));
        return Ok(Exit::Ok);
    }
    let mut changes: Vec<(&Commit, Change)> = events
        .iter()
        .map(|event| (&event.commit, names.read(event)))
        .collect();
    // A folder that gets its own repository says it there and in the store,
    // a moment apart: once is enough.
    let mut opened: Vec<(String, u64)> = Vec::new();
    changes.retain(|(commit, change)| {
        let is_told = opened
            .iter()
            .any(|(path, date)| *path == change.path && date.abs_diff(commit.date) < 60);
        if change.kind == Kind::Opened && !is_told {
            opened.push((change.path.clone(), commit.date));
        }
        change.kind != Kind::Opened || !is_told
    });
    let rows: Vec<(String, String, &Commit, String)> = changes
        .into_iter()
        .map(|(commit, change)| {
            let what = describe(m, &change, &commit.message);
            let when = ctx.clock.moment(m, commit.date);
            (when, subject(m, &change), commit, what)
        })
        .collect();
    let width = |widths: &mut dyn Iterator<Item = usize>| widths.max().unwrap_or(0);
    let when_width = width(&mut rows.iter().map(|row| row.0.width()));
    let who_width =
        width(&mut rows.iter().map(|row| clean(&row.2.author).width())).min(NAME_COLUMN / 2);
    let subject_width = width(&mut rows.iter().map(|row| row.1.width())).min(NAME_COLUMN);
    for (when, subject, commit, what) in &rows {
        let line = Line::new()
            .text("  ")
            .dim(pad_right(when, when_width + 2))
            .text(pad_right(
                &cut(&clean(&commit.author), who_width),
                who_width + 2,
            ));
        ctx.out.line(if subject.is_empty() {
            line.text(what.as_str())
        } else {
            line.strong(pad_right(subject, subject_width + 2))
                .text(what.as_str())
        });
    }
    if has_more {
        ctx.out
            .line(older(ctx, folder.unwrap_or_default(), limit * 2));
    }
    Ok(Exit::Ok)
}

/// "Older changes: chjave log clients -n 40".
fn older(ctx: &Ctx, path: &str, limit: usize) -> Line {
    let path = if path.is_empty() {
        String::new()
    } else {
        format!("{} ", quote(path))
    };
    Line::new()
        .text("  ")
        .dim(ctx.m.log_older())
        .text(format!("chjave log {path}-n {limit}"))
}

// ------------------------------------------------------------ one change

/// The names of the store that hold a space. The message of a change may
/// leave a doubt about them: "Add my bank". Knowing them settles it.
pub struct Spaced(Vec<String>);

impl Spaced {
    pub fn of(store: &Store) -> chjave_core::Result<Self> {
        let mut names: Vec<String> = store
            .entries()?
            .into_iter()
            .map(|entry| entry.path)
            .collect();
        names.extend(store.folders()?);
        names.retain(|name| name.contains(char::is_whitespace));
        Ok(Self(names))
    }

    pub fn read(&self, event: &Event) -> Change {
        let change = event.change();
        if change.kind != Kind::Other {
            return change;
        }
        self.0
            .iter()
            .map(|name| event.change_about(name))
            .find(|change| change.kind != Kind::Other)
            .unwrap_or(change)
    }
}

/// What a change is about: an entry, a folder, the whole store. Empty when
/// its description says everything.
pub fn subject(m: &Messages, change: &Change) -> String {
    match change.kind {
        Kind::Other | Kind::Imported => String::new(),
        _ if change.path == "/" => m.log_whole_store().to_string(),
        _ => change.path.clone(),
    }
}

/// What a change did, in words: "edited: password, notes". `message` is
/// said as it is when Chjave did not write it.
pub fn describe(m: &Messages, change: &Change, message: &str) -> String {
    match change.kind {
        Kind::Other => clean(message.lines().next().unwrap_or_default()),
        Kind::Imported => m.log_imported(&change.path),
        Kind::Renamed => {
            let parent = |path: &str| path.rsplit_once('/').map(|(parent, _)| parent.to_string());
            m.log_renamed(
                &change.previous,
                parent(&change.previous) == parent(&change.path),
            )
        }
        Kind::Shared => m.log_shared(&clean(&change.previous)),
        Kind::Unshared => m.log_unshared(&clean(&change.previous)),
        Kind::Joined if !change.previous.is_empty() => m.log_joined(&clean(&change.previous)),
        Kind::Restored if change.fields.is_empty() => m.log_brought_back().to_string(),
        Kind::FileAdded | Kind::FileReplaced | Kind::FileRemoved | Kind::FileRenamed => {
            m.log_files(change.kind, &change.fields, &change.previous)
        }
        kind if change.fields.is_empty() => m.change_kind(kind).to_string(),
        kind => {
            let fields: Vec<&str> = change
                .fields
                .iter()
                .map(|field| m.changed_field(field))
                .collect();
            m.log_with_fields(m.change_kind(kind), &fields.join(", "))
        }
    }
}

fn json(ctx: &Ctx, space: &str, commit: &Commit, change: Change) -> ChangeJson {
    let previous = Some(change.previous).filter(|previous| !previous.is_empty());
    let is_about_a_person = matches!(change.kind, Kind::Shared | Kind::Unshared | Kind::Joined);
    let (person, from) = if is_about_a_person {
        (previous, None)
    } else {
        (None, previous)
    };
    ChangeJson {
        version: None,
        current: None,
        id: commit.id.clone(),
        date: ctx.clock.iso(commit.date),
        author: commit.author.clone(),
        space: places::word(space).to_string(),
        action: action(change.kind),
        // For an import, the core keeps the number of entries there.
        path: Some(change.path).filter(|path| !path.is_empty() && change.kind != Kind::Imported),
        from,
        person,
        fields: change.fields,
        message: commit.message.clone(),
    }
}

pub fn action(kind: Kind) -> &'static str {
    match kind {
        Kind::Added => "added",
        Kind::Edited => "edited",
        Kind::Removed => "removed",
        Kind::Renamed => "renamed",
        Kind::Restored => "restored",
        Kind::Settled => "settled",
        Kind::Imported => "imported",
        Kind::Shared => "shared",
        Kind::Unshared => "unshared",
        Kind::Opened => "opened",
        Kind::Joined => "joined",
        Kind::Left => "left",
        Kind::FileAdded => "file_added",
        Kind::FileReplaced => "file_replaced",
        Kind::FileRemoved => "file_removed",
        Kind::FileRenamed => "file_renamed",
        Kind::Other => "other",
    }
}
