//! `chjave restore`: go back to an old version of an entry, or bring back
//! one that was deleted, or a whole folder.
//!
//! Before anything is written, it says what changes, field by field,
//! without showing a secret. Going back adds a version, it never erases
//! one: the last line gives the command that undoes it. And it says the
//! truth about the site: the old password is back here, not there.
//!
//! Without `--to`, the versions are listed and one is chosen.

mod choose;

use chjave_core::Error;
use chjave_core::dev::quote;
use chjave_core::secret::Secret;
use chjave_core::store::{Gone, Store, Version};
use clap::Args;
use serde::Serialize;

use self::choose::Choice;
use super::add::ask;
use super::add::form::Progress;
use super::log::{needs_history, version_rows};
use super::sync::send_after_change;
use super::{DOT, places, question};
use crate::cli::Field;
use crate::context::Ctx;
use crate::exit::{Exit, Failure, Outcome};
use crate::history::Kind;
use crate::readers::Readers;
use crate::style::{Line, pad_right};

const LABELS: usize = 15;
/// The least that names a commit, as Git itself wants.
const SHORTEST_ID: usize = 4;

const FIELDS: [Field; 7] = [
    Field::Password,
    Field::Username,
    Field::Url,
    Field::Otp,
    Field::Env,
    Field::Expires,
    Field::Notes,
];

#[derive(Args, Debug)]
pub struct RestoreArgs {
    #[arg(value_name = "PATH")]
    pub path: String,

    #[arg(long, value_name = "VERSION")]
    pub to: Option<String>,

    // The values are listed in the translated help, not by `clap`.
    #[arg(long, value_enum, value_name = "NAME", hide_possible_values = true)]
    pub field: Vec<Field>,

    #[arg(short, long)]
    pub yes: bool,
}

#[derive(Serialize)]
struct Report<'a> {
    path: &'a str,
    /// The version it went back to, and the one it is now.
    from_version: usize,
    version: usize,
    commit: &'a str,
    restored: &'a [&'a str],
    sent: bool,
}

/// For a folder that comes back.
#[derive(Serialize)]
struct FolderReport<'a> {
    path: &'a str,
    entries: &'a [String],
    sent: bool,
}

pub fn run(ctx: &Ctx, args: &RestoreArgs) -> Outcome {
    let m = &ctx.m;
    let store = ctx.store()?;
    needs_history(ctx, &store)?;
    let path = args.path.trim_matches('/');
    let versions = store.past(path)?;
    if !store.contains(path) {
        return deleted(ctx, &store, path, &versions, args);
    }
    if versions.len() < 2 {
        return Err(Failure::message(m.restore_only_one(path)));
    }

    let index = match &args.to {
        Some(wanted) => find(ctx, path, &versions, wanted)?,
        None if ctx.can_ask() => match choose(ctx, path, &versions)? {
            Some(index) => index,
            None => return Ok(Exit::Error),
        },
        None => return Err(Failure::Usage(m.restore_say_which(path))),
    };
    let number = versions.len() - index;
    let version = &versions[index];
    let current = store.read(path)?;
    let old = store
        .read_version(&version.path, &version.commit.id)
        .map_err(|error| unreadable(ctx, error))?;

    let mut changed = old.changed_fields(&current);
    if !args.field.is_empty() {
        changed.retain(|name| args.field.iter().any(|field| field.name() == *name));
    }
    if changed.is_empty() {
        ctx.err
            .line(Line::mark("·").text(m.restore_same(path, number)));
        if ctx.json {
            report(ctx, path, version, number, versions.len(), &[], false);
        }
        return Ok(Exit::Ok);
    }

    if !args.yes {
        let sides = Sides {
            versions: &versions,
            index,
            old: &old,
            current: &current,
        };
        preview(ctx, path, &sides, &changed);
    }
    if !question::confirm(ctx, m.restore_question(), args.yes)? {
        return Ok(Exit::Error);
    }
    let restored = if args.field.is_empty() {
        store.bring_back(path, version)?
    } else {
        store.restore(path, version, &changed)?
    };
    ctx.remember(path, &store.read(path)?, false);
    let sending = send_after_change(ctx, &store);
    let now = versions.len() + 1;
    if ctx.json {
        report(ctx, path, version, number, now, &restored, sending.sent);
    }
    let names: Vec<&str> = restored.iter().map(|name| m.changed_field(name)).collect();
    let mut details = format!("{DOT}{}{DOT}{}", names.join(", "), m.restore_now(now));
    if sending.sent {
        details.push_str(&format!("{DOT}{}", m.word_sent()));
    }
    if !args.yes {
        ctx.err.blank();
    }
    ctx.err
        .line(Line::ok().strong(m.restored(path)).dim(details));
    ctx.err
        .line(Line::more().dim(m.restore_to_undo()).text(format!(
            "chjave restore {} --to v{}",
            quote(path),
            versions.len()
        )));
    if let Some(warning) = sending.warning {
        ctx.err.line(warning);
    }
    Ok(Exit::Ok)
}

/// An entry that is no longer there. Nothing is replaced, so nothing is
/// asked.
fn deleted(
    ctx: &Ctx,
    store: &Store,
    path: &str,
    versions: &[Version],
    args: &RestoreArgs,
) -> Outcome {
    let m = &ctx.m;
    if versions.is_empty() {
        return folder(ctx, store, path, args);
    }
    if let Some(Gone::Moved { to, .. }) = store.gone(path)? {
        return Err(Failure::Message {
            text: m.log_moved(path, &to),
            detail: Some(format!(
                "{}chjave restore {}",
                m.restore_a_version(),
                quote(&to)
            )),
            exit: Exit::NotFound,
        });
    }
    if !args.field.is_empty() {
        return Err(Failure::Usage(m.restore_no_field(path)));
    }
    let index = match &args.to {
        Some(wanted) => find(ctx, path, versions, wanted)?,
        None => 0,
    };
    let number = versions.len() - index;
    let version = &versions[index];
    let restored = store
        .bring_back(path, version)
        .map_err(|error| unreadable(ctx, error))?;
    ctx.remember(path, &store.read(path)?, false);
    let sending = send_after_change(ctx, store);
    if ctx.json {
        let now = versions.len() + 1;
        report(ctx, path, version, number, now, &restored, sending.sent);
    }
    let readers: Vec<String> = Readers::new()
        .of(store, path)
        .iter()
        .map(|reader| reader.label().to_string())
        .collect();
    let mut details = format!("{DOT}{}", m.encrypted_for(&readers));
    if sending.sent {
        details.push_str(&format!("{DOT}{}", m.word_sent()));
    }
    ctx.err
        .line(Line::ok().strong(m.restore_is_back(path)).dim(details));
    let date = ctx.clock.full_date(m, version.commit.date);
    ctx.err
        .line(Line::more().dim(m.restore_as_on(&date, &version.commit.author, number)));
    if let Some(warning) = sending.warning {
        ctx.err.line(warning);
    }
    Ok(Exit::Ok)
}

/// A folder that was deleted, or that lost entries with one that was: all
/// it had comes back. Nothing is replaced here either.
fn folder(ctx: &Ctx, store: &Store, path: &str, args: &RestoreArgs) -> Outcome {
    let m = &ctx.m;
    let lost = store.lost_with(path)?;
    if lost.is_empty() {
        return Err(if places::is_folder(store, path) {
            Failure::Usage(m.restore_folder_lost_nothing(path))
        } else {
            Error::EntryNotFound {
                path: path.to_string(),
            }
            .into()
        });
    }
    if args.to.is_some() || !args.field.is_empty() {
        return Err(Failure::Usage(m.restore_folder_is_whole(path)));
    }
    let undone = store.undelete(path);
    // If it stopped halfway, what came back is there to stay.
    let back: Vec<String> = lost
        .into_iter()
        .filter(|path| store.contains(path))
        .collect();
    for path in &back {
        if let Ok(secret) = store.read(path) {
            ctx.remember(path, &secret, false);
        }
    }
    let sending = send_after_change(ctx, store);
    if ctx.json {
        ctx.print_json(&FolderReport {
            path,
            entries: &back,
            sent: sending.sent,
        });
    }
    if let Err(error) = undone {
        if !back.is_empty() {
            ctx.err.line(Line::warn().text(m.restore_some_back(&back)));
        }
        return Err(unreadable(ctx, error));
    }
    let mut details = format!("{DOT}{}", m.entries(back.len()));
    if sending.sent {
        details.push_str(&format!("{DOT}{}", m.word_sent()));
    }
    ctx.err
        .line(Line::ok().strong(m.restore_is_back(path)).dim(details));
    for path in &back {
        ctx.err.line(Line::more().text(path.as_str()));
    }
    if let Some(warning) = sending.warning {
        ctx.err.line(warning);
    }
    Ok(Exit::Ok)
}

fn report(
    ctx: &Ctx,
    path: &str,
    version: &Version,
    from_version: usize,
    now: usize,
    restored: &[&str],
    sent: bool,
) {
    ctx.print_json(&Report {
        path,
        from_version,
        version: now,
        commit: &version.commit.id,
        restored,
        sent,
    });
}

/// The index of the version called `wanted`: "v3", "3", or the start of
/// its commit.
fn find(ctx: &Ctx, path: &str, versions: &[Version], wanted: &str) -> Result<usize, Failure> {
    position(versions, wanted)
        .ok_or_else(|| Failure::not_found(ctx.m.restore_no_version(path, wanted, versions.len())))
}

fn position(versions: &[Version], wanted: &str) -> Option<usize> {
    let wanted = wanted.trim().to_lowercase();
    let number = wanted.strip_prefix('v').unwrap_or(&wanted);
    if let Ok(number) = number.parse::<usize>()
        && (1..=versions.len()).contains(&number)
    {
        return Some(versions.len() - number);
    }
    if wanted.len() < SHORTEST_ID {
        return None;
    }
    let mut found = versions
        .iter()
        .enumerate()
        .filter(|(_, version)| version.commit.id.starts_with(&wanted));
    let (index, _) = found.next()?;
    // Two versions that start the same: none is meant for sure.
    found.next().is_none().then_some(index)
}

/// Lets the person pick a version. `None` when they gave up.
fn choose(ctx: &Ctx, path: &str, versions: &[Version]) -> Result<Option<usize>, Failure> {
    let m = &ctx.m;
    let mut choice = Choice::new(m, path, version_rows(ctx, versions, true));
    let progress = ask::fill(&mut choice, ctx.err.paint())
        .map_err(|error| Failure::with_detail(m.unexpected(), error.to_string()))?;
    match progress {
        Progress::Done => Ok(Some(choice.chosen())),
        Progress::Interrupted => Err(Failure::Quiet(Exit::Interrupted)),
        Progress::Cancelled | Progress::Continue => {
            ctx.err.line(Line::new().dim(m.nothing_changed()));
            Ok(None)
        }
    }
}

/// An old version may have been written for other keys: before a folder
/// was shared with us, for instance.
fn unreadable(ctx: &Ctx, error: Error) -> Failure {
    match error {
        Error::KeyMissing { .. } => Failure::Message {
            text: ctx.m.restore_not_for_you(),
            detail: Some(ctx.m.restore_not_for_you_why()),
            exit: Exit::Key,
        },
        error => error.into(),
    }
}

// ------------------------------------------------------------ the preview

struct Sides<'a> {
    versions: &'a [Version],
    /// The version to go back to.
    index: usize,
    old: &'a Secret,
    current: &'a Secret,
}

/// What will change, field by field. A field nobody ever filled is not
/// worth a line.
fn preview(ctx: &Ctx, path: &str, sides: &Sides, changed: &[&str]) {
    let m = &ctx.m;
    let version = &sides.versions[sides.index];
    let number = sides.versions.len() - sides.index;
    let date = ctx.clock.full_date(m, version.commit.date);
    ctx.err.line(
        Line::new()
            .strong(m.restore_title(path, &date))
            .dim(format!(
                "{DOT}v{number}, {}",
                m.word_by(&version.commit.author)
            )),
    );
    ctx.err.blank();
    for field in FIELDS {
        let row = Line::more().dim(pad_right(m.field_label(field), LABELS));
        if changed.contains(&field.name()) {
            let (now, then) = (
                value(ctx, sides, field, sides.current, 0),
                value(ctx, sides, field, sides.old, sides.index),
            );
            ctx.err.line(row.text(now).dim("  →  ").strong(then));
        } else if is_filled(sides.current, field) {
            ctx.err.line(row.dim(m.restore_unchanged()));
        }
    }
    ctx.err.blank();
    ctx.err
        .line(Line::more().text(m.restore_nothing_lost(sides.versions.len())));
    if changed.contains(&"password") {
        ctx.err
            .line(Line::more().dim(m.restore_site_does_not_change()));
    }
}

fn is_filled(secret: &Secret, field: Field) -> bool {
    plain(secret, field).is_some()
        || match field {
            Field::Password => !secret.password.is_empty(),
            Field::Otp => secret.has_otp(),
            Field::Notes => !secret.notes.is_empty(),
            _ => false,
        }
}

/// The value of a field that is not secret.
fn plain(secret: &Secret, field: Field) -> Option<&str> {
    let value = match field {
        Field::Username => secret.username.as_deref(),
        Field::Url => secret.url.as_deref(),
        Field::Env => secret.env.as_deref(),
        Field::Expires => secret.expires.as_deref(),
        Field::Password | Field::Otp | Field::Notes => None,
    };
    value.map(str::trim).filter(|value| !value.is_empty())
}

/// What a field held in the version `index`. A secret is told apart by the
/// version that wrote it, never shown: "the one of v3 (Nov 12, Ada)".
fn value(ctx: &Ctx, sides: &Sides, field: Field, secret: &Secret, index: usize) -> String {
    let m = &ctx.m;
    if let Some(value) = plain(secret, field) {
        return value.to_string();
    }
    if !is_filled(secret, field) {
        return m.restore_none().to_string();
    }
    if field == Field::Notes {
        return m.hidden_lines(secret.notes.lines().count());
    }
    let origin = origin(sides.versions, index, field.name());
    let commit = &sides.versions[origin].commit;
    let date = ctx.clock.date(m, commit.date);
    m.restore_the_one_of(sides.versions.len() - origin, &date, &commit.author)
}

/// The index of the version where a field took the value it has in the
/// version `index`: the last one, up to there, that touched it.
fn origin(versions: &[Version], index: usize, field: &str) -> usize {
    let touched = |version: &Version| {
        let change = version.change();
        match change.kind {
            Kind::Edited | Kind::Restored => {
                // Without a list of fields, any of them may have changed.
                change.fields.is_empty() || change.fields.iter().any(|name| name == field)
            }
            // Encrypted again, or elsewhere: the same content.
            Kind::Renamed
            | Kind::Shared
            | Kind::Unshared
            | Kind::Removed
            | Kind::Joined
            | Kind::Left
            | Kind::FileAdded
            | Kind::FileReplaced
            | Kind::FileRemoved
            | Kind::FileRenamed => false,
            Kind::Added | Kind::Imported | Kind::Settled | Kind::Opened | Kind::Other => true,
        }
    };
    versions[index..]
        .iter()
        .position(touched)
        .map_or(versions.len() - 1, |found| index + found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chjave_core::git::Commit;

    /// Newest first, as the store gives them.
    fn versions(messages: &[&str]) -> Vec<Version> {
        messages
            .iter()
            .enumerate()
            .map(|(index, message)| Version {
                space: String::new(),
                path: "mindlet/github".to_string(),
                commit: Commit {
                    id: format!("{}abc{index}", "12345".repeat(2)),
                    author: "Ada".to_string(),
                    date: 1_000 - index as u64,
                    message: message.to_string(),
                },
            })
            .collect()
    }

    #[test]
    fn a_version_has_a_number_and_a_commit() {
        let list = versions(&[
            "Edit mindlet/github",
            "Edit mindlet/github",
            "Add mindlet/github",
        ]);
        assert_eq!(position(&list, "v1"), Some(2));
        assert_eq!(position(&list, "3"), Some(0));
        assert_eq!(position(&list, "V2"), Some(1));
        assert_eq!(position(&list, "v4"), None);
        assert_eq!(position(&list, "0"), None);
        assert_eq!(position(&list, "1234512345ABC1"), Some(1));
        // The start of all three: which one is meant?
        assert_eq!(position(&list, "12345"), None);
        assert_eq!(position(&list, "ffff"), None);
        assert_eq!(position(&list, "yesterday"), None);
    }

    #[test]
    fn a_secret_is_dated_by_the_change_that_wrote_it() {
        let list = versions(&[
            "Edit mindlet/github: username",
            "Share mindlet with Camille",
            "Edit mindlet/github: password, notes",
            "Edit mindlet/github: url",
            "Add mindlet/github",
        ]);
        assert_eq!(origin(&list, 0, "password"), 2);
        assert_eq!(origin(&list, 3, "password"), 4);
        assert_eq!(origin(&list, 0, "otp"), 4);
        assert_eq!(origin(&list, 0, "username"), 0);
    }
}
