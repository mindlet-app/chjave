//! `chjave log`: what happened, when, by whom.
//!
//! To one entry: its versions, numbered from the first, under every name it
//! had. To a folder or the whole store: the changes, newest first. Which
//! fields changed is said, never their values: it all comes from the
//! messages of the commits, and nothing is decrypted.

use chjave_core::change;
use chjave_core::git::Commit;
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
    if store.repository()?.exists() {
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
            detail: Some(format!("{}chjave log {to}", m.log_its_history())),
            exit: Exit::NotFound,
        });
    }
    let deleted = match gone {
        Some(Gone::Removed(commit)) => Some(commit),
        _ => None,
    };
    let shown = limit.unwrap_or(versions.len()).min(versions.len());

    if ctx.json {
        let deleted = deleted.map(|commit| json(ctx, &commit, Some(path)));
        let is_there = deleted.is_none();
        ctx.print_json(&EntryJson {
            path: path.to_string(),
            versions: versions[..shown]
                .iter()
                .enumerate()
                .map(|(index, version)| ChangeJson {
                    version: Some(versions.len() - index),
                    current: Some(is_there && index == 0),
                    ..json(ctx, &version.commit, Some(&version.path))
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
    if let Some(commit) = &deleted {
        let commits = [commit.clone()];
        let widths = Widths::of(
            ctx,
            commits.iter().chain(versions.iter().map(|v| &v.commit)),
        );
        ctx.out.line(
            Line::new()
                .text("  ")
                .dim(pad_right("—", NUMBER_COLUMN))
                .join(widths.row(ctx, commit, &describe(&ctx.m, commit, Some(path))))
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
                .text(format!("chjave restore {path}")),
        );
    } else if versions.len() > 1 {
        ctx.err.blank();
        ctx.err
            .line(Line::new().text("  ").dim(m.log_to_go_back()).text(format!(
                "chjave restore {path} --to v{}",
                versions.len() - 1
            )));
    }
    Ok(Exit::Ok)
}

const NUMBER_COLUMN: usize = 5;

/// One row per version, newest first: "v4  Nov 12 09:14  Ada  edited:
/// password  a3f9c1e". The same rows are what `chjave restore` chooses in.
pub fn version_rows(ctx: &Ctx, versions: &[Version], is_there: bool) -> Vec<Line> {
    let widths = Widths::of(ctx, versions.iter().map(|version| &version.commit));
    versions
        .iter()
        .enumerate()
        .map(|(index, version)| {
            let number = format!("v{}", versions.len() - index);
            let what = describe(&ctx.m, &version.commit, Some(&version.path));
            let row = Line::new()
                .text("  ")
                .strong(pad_right(&number, NUMBER_COLUMN))
                .join(widths.row(ctx, &version.commit, &what));
            if index == 0 && is_there {
                row.push(Role::Good, ctx.m.log_current_mark())
            } else {
                row
            }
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
    fn of<'a>(ctx: &Ctx, commits: impl Iterator<Item = &'a Commit>) -> Self {
        let mut widths = Self {
            when: 0,
            who: 0,
            what: 0,
        };
        for commit in commits {
            widths.when = widths
                .when
                .max(ctx.clock.moment(&ctx.m, commit.date).width());
            widths.who = widths.who.max(clean(&commit.author).width());
            // Close enough: the name of the entry is not known here, and
            // only matters for a name with a space.
            widths.what = widths.what.max(describe(&ctx.m, commit, None).width());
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
    let root = folder.map(|folder| store.root().join(folder));
    // One more than asked, to know whether there are others.
    let mut commits = store.repository()?.log(limit + 1, root.as_deref())?;
    if commits.is_empty()
        && let Some(folder) = folder
    {
        return Err(Failure::not_found(m.no_such_folder(folder)));
    }
    let has_more = commits.len() > limit;
    commits.truncate(limit);
    // A message alone leaves a doubt about a name with a space: the names
    // of the store settle it.
    let spaced: Vec<String> = store
        .entries()?
        .into_iter()
        .map(|entry| entry.path)
        .filter(|path| path.contains(char::is_whitespace))
        .collect();
    let name_of = |commit: &Commit| {
        spaced
            .iter()
            .map(String::as_str)
            .find(|path| read(commit, Some(path)).kind != Kind::Other)
            .filter(|_| read(commit, None).kind == Kind::Other)
    };

    if ctx.json {
        ctx.print_json(&StoreJson {
            path: folder.map(str::to_string),
            changes: commits
                .iter()
                .map(|commit| json(ctx, commit, name_of(commit)))
                .collect(),
        });
        return Ok(Exit::Ok);
    }
    if commits.is_empty() {
        ctx.err.line(Line::mark("·").text(m.log_nothing_yet()));
        return Ok(Exit::Ok);
    }
    let rows: Vec<(String, String, &Commit, String)> = commits
        .iter()
        .map(|commit| {
            let name = name_of(commit);
            let change = read(commit, name);
            let subject = match change.kind {
                // Said whole: the message is all there is.
                Kind::Other | Kind::Imported => String::new(),
                _ if change.path == "/" => m.log_whole_store().to_string(),
                _ => change.path,
            };
            let when = ctx.clock.moment(m, commit.date);
            (when, subject, commit, describe(&ctx.m, commit, name))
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
        format!("{path} ")
    };
    Line::new()
        .text("  ")
        .dim(ctx.m.log_older())
        .text(format!("chjave log {path}-n {limit}"))
}

// ------------------------------------------------------------ one change

/// Reads the message of a commit. `path` is the name the entry had, when
/// it is known: a name with a space is then understood too, where the
/// message alone would leave a doubt.
pub fn read(commit: &Commit, path: Option<&str>) -> change::Change {
    let known = change::Change::read(&commit.message);
    let (Kind::Other, Some(path)) = (known.kind, path) else {
        return known;
    };
    let nothing = |kind| change::Change {
        kind,
        path: path.to_string(),
        fields: Vec::new(),
        previous: String::new(),
    };
    for (verb, kind) in [
        ("Add", Kind::Added),
        ("Edit", Kind::Edited),
        ("Remove", Kind::Removed),
        ("Restore", Kind::Restored),
    ] {
        let Some(rest) = commit.message.strip_prefix(&format!("{verb} {path}")) else {
            continue;
        };
        if rest.is_empty() {
            return nothing(kind);
        }
        if let Some(fields) = rest.strip_prefix(": ") {
            return change::Change {
                fields: fields.split(", ").map(str::to_string).collect(),
                ..nothing(kind)
            };
        }
    }
    let moved = commit
        .message
        .strip_prefix("Rename ")
        .and_then(|rest| rest.trim_end_matches('.').strip_suffix(path))
        .and_then(|rest| rest.strip_suffix(" to "));
    match moved {
        Some(from) => change::Change {
            previous: from.to_string(),
            ..nothing(Kind::Renamed)
        },
        None => known,
    }
}

/// What a change did, in words: "edited: password, notes".
pub fn describe(m: &Messages, commit: &Commit, path: Option<&str>) -> String {
    let change = read(commit, path);
    match change.kind {
        Kind::Other => clean(&commit.message),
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

fn json(ctx: &Ctx, commit: &Commit, path: Option<&str>) -> ChangeJson {
    let change = read(commit, path);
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
        action: action(change.kind),
        // For an import, the core keeps the number of entries there.
        path: Some(change.path)
            .filter(|path| !path.is_empty() && change.kind != Kind::Imported)
            .or(path.map(str::to_string)),
        from,
        person,
        fields: change.fields,
        message: commit.message.clone(),
    }
}

fn action(kind: Kind) -> &'static str {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn commit(message: &str) -> Commit {
        Commit {
            id: "a3f9c1e0".to_string(),
            author: "Ada".to_string(),
            date: 0,
            message: message.to_string(),
        }
    }

    #[test]
    fn a_name_with_a_space_is_understood_once_known() {
        let edit = commit("Edit perso/mon compte: password, otp");
        assert_eq!(read(&edit, None).kind, Kind::Other);
        let change = read(&edit, Some("perso/mon compte"));
        assert_eq!(change.kind, Kind::Edited);
        assert_eq!(change.fields, ["password", "otp"]);

        let moved = commit("Rename mon compte to perso/mon compte");
        let change = read(&moved, Some("perso/mon compte"));
        assert_eq!(change.kind, Kind::Renamed);
        assert_eq!(change.previous, "mon compte");

        // Another entry whose name starts the same.
        let other = commit("Edit perso/mon compte pro: password");
        assert_eq!(read(&other, Some("perso/mon compte")).kind, Kind::Other);
    }
}
