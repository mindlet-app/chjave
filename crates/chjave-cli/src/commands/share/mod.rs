//! `chjave share`: who reads what, and changing that.
//!
//! Alone, it lists the folders that say who can read them. With a folder,
//! its people and their keys. `--with` adds someone (`add.rs`), `--revoke`
//! takes someone off (`revoke.rs`), `--export-key` writes your own public
//! key, to give to whoever shares with you (`export.rs`).
//!
//! Sharing is encrypting for one more key: the core does it. Here is what
//! a person must know before, said with names. Nothing is written without a
//! yes, and nothing secret is ever shown.

pub mod add;
mod export;
mod revoke;

use std::io::{self, Write};
use std::path::PathBuf;

use chjave_core::dev::quote;
use chjave_core::gpg::Gpg;
use chjave_core::keys::KnownKeys;
use chjave_core::share::{Door, Person, Sharing, door, sharing};
use chjave_core::store::Store;
use clap::Args;
use serde::Serialize;
use unicode_width::UnicodeWidthStr;

use super::places::word;
use super::{DOT, places};
use crate::context::Ctx;
use crate::exit::{Exit, Failure, Outcome};
use crate::history::remote_label;
use crate::style::{Line, Paint, clean, pad_right};

#[derive(Args, Debug)]
pub struct ShareArgs {
    #[arg(value_name = "FOLDER")]
    pub folder: Option<String>,

    /// The public key of the person to add, in a file.
    #[arg(long, value_name = "FILE", requires = "folder", conflicts_with_all = ["revoke", "export_key"])]
    pub with: Option<PathBuf>,

    #[arg(long, value_name = "FINGERPRINT", requires = "with")]
    pub fingerprint: Option<String>,

    #[arg(
        long,
        value_name = "PERSON",
        requires = "folder",
        conflicts_with = "export_key"
    )]
    pub revoke: Option<String>,

    #[arg(long, value_name = "FILE", conflicts_with = "folder")]
    pub export_key: Option<PathBuf>,

    #[arg(long, value_name = "KEY", requires = "export_key")]
    pub key: Option<String>,

    #[arg(short, long)]
    pub yes: bool,
}

pub fn run(ctx: &Ctx, args: &ShareArgs) -> Outcome {
    if let Some(file) = &args.export_key {
        return export::run(ctx, file, args.key.as_deref());
    }
    let store = ctx.store()?;
    let gpg = Gpg::find()?;
    let known = KnownKeys::from(&gpg);
    let Some(typed) = args.folder.as_deref() else {
        return overview(ctx, &store, &known);
    };
    // "/" is the whole store.
    let folder = typed.trim_matches('/');
    if !folder.is_empty() && !places::is_folder(&store, folder) {
        return Err(if store.contains(folder) {
            Failure::Usage(ctx.m.share_is_an_entry(folder))
        } else {
            Failure::not_found(ctx.m.no_such_folder(folder))
        });
    }
    let place = Place::read(&store, &known, folder)?;
    if let Some(file) = &args.with {
        add::run(ctx, &store, &gpg, &place, file, args)
    } else if let Some(person) = &args.revoke {
        revoke::run(ctx, &store, &gpg, &place, person, args)
    } else {
        people(ctx, &store, &known, &place)
    }
}

/// A folder, who reads it, and the entries its list decides for.
pub struct Place {
    /// "" for the whole store.
    folder: String,
    sharing: Sharing,
    /// The entries that follow the same list: those a change here encrypts
    /// again.
    entries: Vec<String>,
    /// The folders inside with a list of their own: a change here does not
    /// touch them.
    apart: Vec<String>,
}

impl Place {
    pub fn read(store: &Store, known: &KnownKeys, folder: &str) -> Result<Self, Failure> {
        let sharing = sharing(store, known, folder)?;
        let is_inside = |path: &str| folder.is_empty() || path.starts_with(&format!("{folder}/"));
        let mut entries = Vec::new();
        for path in places::entries_in(store, folder)? {
            let parent = path.rsplit_once('/').map_or("", |(parent, _)| parent);
            if store.folder_recipients(parent)?.0 == sharing.decided_by {
                entries.push(path);
            }
        }
        let apart = store
            .id_files()?
            .into_iter()
            .map(|(path, _)| path)
            .filter(|path| !path.is_empty() && path != folder && is_inside(path))
            .collect();
        Ok(Self {
            folder: folder.to_string(),
            sharing,
            entries,
            apart,
        })
    }

    /// True when the folder has its own list; false when it follows the one
    /// of a folder above it.
    fn has_own_list(&self) -> bool {
        self.sharing.decided_by == self.folder
    }

    pub fn names(&self) -> Vec<String> {
        self.sharing.people.iter().map(name).collect()
    }

    /// Everybody but you.
    pub fn others(&self) -> Vec<String> {
        let people = self.sharing.people.iter();
        people.filter(|person| !person.is_mine).map(name).collect()
    }
}

/// The name of someone, safe to print: it was written by whoever made the
/// key.
fn name(person: &Person) -> String {
    clean(&person.name())
}

/// How a folder is said: the root is the whole store.
fn folder_name(ctx: &Ctx, folder: &str) -> String {
    if folder.is_empty() {
        ctx.m.log_whole_store().to_string()
    } else {
        folder.to_string()
    }
}

/// A fingerprint whole, in groups of four, as it is read aloud: "F83D 94AC
/// …", with a wider gap in the middle.
pub fn spoken(fingerprint: &str) -> String {
    let characters: Vec<char> = fingerprint.chars().collect();
    let groups: Vec<String> = characters
        .chunks(4)
        .map(|group| group.iter().collect())
        .collect();
    let half = groups.len().div_ceil(2);
    let (first, last) = groups.split_at(half);
    format!("{}  {}", first.join(" "), last.join(" "))
}

/// Says where the repository of `folder` is, since reading an entry takes
/// both the key and the files. Empty when it stays on this Mac.
fn remote(store: &Store, folder: &str) -> Option<String> {
    let url = store.space_of(folder).ok()?.repository.remote_url()?;
    Some(remote_label(&url))
}

/// Runs `work` under a line that says what takes time, erased once done:
/// a folder of a hundred entries takes a few seconds.
pub fn while_waiting<T>(ctx: &Ctx, what: &str, work: impl FnOnce() -> T) -> T {
    let shown = ctx.err.is_terminal() && ctx.err.paint() != Paint::Nothing;
    if shown {
        ctx.err.prompt(Line::new().dim(what));
    }
    let result = work();
    if shown {
        // Back to the start of the line, then erase it.
        let _ = write!(io::stderr(), "\r\x1b[2K");
    }
    result
}

// ------------------------------------------------------------ who reads what

#[derive(Serialize)]
struct PersonJson {
    name: String,
    /// As the store names the key.
    recipient: String,
    fingerprint: Option<String>,
    email: Option<String>,
    /// The private half is on this machine.
    mine: bool,
    /// When you checked the fingerprint with its owner.
    checked: Option<String>,
}

impl PersonJson {
    fn of(ctx: &Ctx, person: &Person) -> Self {
        Self {
            name: person.name(),
            recipient: person.recipient.clone(),
            fingerprint: person.key.as_ref().map(|key| key.fingerprint.clone()),
            email: person
                .key
                .as_ref()
                .map(|key| key.email().to_string())
                .filter(|email| !email.is_empty()),
            mine: person.is_mine,
            checked: person.certified.map(|date| ctx.clock.iso(date)),
        }
    }
}

#[derive(Serialize)]
struct FolderJson {
    /// "/" for the whole store.
    folder: String,
    /// The folder whose list decides.
    decided_by: String,
    /// How many entries follow this list.
    entries: usize,
    people: Vec<PersonJson>,
}

impl FolderJson {
    fn of(ctx: &Ctx, place: &Place) -> Self {
        Self {
            folder: word(&place.folder).to_string(),
            decided_by: word(&place.sharing.decided_by).to_string(),
            entries: place.entries.len(),
            people: place
                .sharing
                .people
                .iter()
                .map(|person| PersonJson::of(ctx, person))
                .collect(),
        }
    }
}

/// `chjave share`: every folder with a list of its own.
fn overview(ctx: &Ctx, store: &Store, known: &KnownKeys) -> Outcome {
    let m = &ctx.m;
    let places: Vec<Place> = store
        .id_files()?
        .into_iter()
        .map(|(folder, _)| Place::read(store, known, &folder))
        .collect::<Result<_, _>>()?;
    if places.is_empty() {
        return Err(chjave_core::Error::NoRecipients.into());
    }
    if ctx.json {
        let list: Vec<FolderJson> = places
            .iter()
            .map(|place| FolderJson::of(ctx, place))
            .collect();
        ctx.print_json(&list);
        return Ok(Exit::Ok);
    }
    let rows: Vec<(String, String, String)> = places
        .iter()
        .map(|place| {
            (
                folder_name(ctx, &place.folder),
                m.entries(place.entries.len()),
                place.names().join(", "),
            )
        })
        .collect();
    let folders = rows.iter().map(|row| row.0.width()).max().unwrap_or(0);
    let entries = rows.iter().map(|row| row.1.width()).max().unwrap_or(0);
    for (folder, count, names) in &rows {
        ctx.out.line(
            Line::new()
                .text("  ")
                .strong(pad_right(folder, folders + 3))
                .dim(pad_right(count, entries + 3))
                .text(names.as_str()),
        );
    }
    ctx.err.blank();
    ctx.err
        .line(Line::new().text("  ").dim(m.share_follows_above()));
    ctx.err.line(
        Line::new()
            .text("  ")
            .dim(m.share_to_see_one())
            .text("chjave share clients"),
    );
    Ok(Exit::Ok)
}

/// `chjave share clients`: its people, and what is known of their keys.
fn people(ctx: &Ctx, store: &Store, known: &KnownKeys, place: &Place) -> Outcome {
    let m = &ctx.m;
    if ctx.json {
        ctx.print_json(&FolderJson::of(ctx, place));
        return Ok(Exit::Ok);
    }
    let folder = folder_name(ctx, &place.folder);
    ctx.out
        .line(Line::new().strong(folder.as_str()).dim(format!(
            "{DOT}{}{DOT}{}",
            m.entries(place.entries.len()),
            m.people(place.sharing.people.len())
        )));
    if !place.has_own_list() {
        let above = folder_name(ctx, &place.sharing.decided_by);
        ctx.out
            .line(Line::new().dim(m.share_follows(&above, place.sharing.decided_by.is_empty())));
    }
    for person in &place.sharing.people {
        ctx.out.blank();
        let status = if person.is_mine {
            m.share_your_key().to_string()
        } else if person.key.is_none() {
            m.share_unknown_key().to_string()
        } else if let Some(date) = person.certified {
            m.share_checked_on(&ctx.clock.full_date(m, date))
        } else {
            m.share_not_checked().to_string()
        };
        let mut line = Line::new().text("  ").strong(name(person));
        if let Some(key) = &person.key
            && !key.email().is_empty()
        {
            line = line.dim(format!(" <{}>", clean(key.email())));
        }
        ctx.out.line(line.dim(format!("{DOT}{status}")));
        if let Some(key) = &person.key {
            ctx.out
                .line(Line::new().text("  ").text(spoken(&key.fingerprint)));
        }
    }
    // In a space, those who come leave their key there.
    let door = match store.space_of(&place.folder)? {
        space if !space.is_store() && space.folder == place.folder => {
            door(store, known, &place.folder)?
        }
        _ => Door::default(),
    };
    let accept = format!("chjave space accept {}", quote(&place.folder));
    for request in &door.requests {
        ctx.err.blank();
        ctx.err
            .line(Line::warn().text(m.space_asks_to_read(&clean(request.key.name()), &folder)));
        ctx.err
            .line(Line::more().dim(m.space_call_then()).text(accept.as_str()));
    }
    let has_unknown = place
        .sharing
        .people
        .iter()
        .any(|person| person.key.is_none());
    if has_unknown {
        // They read what is written, but nothing can be written for them.
        ctx.err.blank();
        ctx.err.line(Line::warn().text(m.share_cannot_write()));
        ctx.err.line(if door.to_check.is_empty() {
            Line::more().dim(m.share_ask_for_the_key()).text(format!(
                "chjave share {} --with FILE",
                quote(word(&place.folder))
            ))
        } else {
            Line::more()
                .dim(m.space_keys_are_there())
                .text(accept.as_str())
        });
    }
    for apart in &place.apart {
        ctx.out.blank();
        ctx.out
            .line(Line::new().text("  ").dim(m.share_apart(apart)));
    }
    Ok(Exit::Ok)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fingerprint_is_cut_for_the_voice() {
        assert_eq!(
            spoken("0123456789ABCDEF01234567A8283691723DCDD4"),
            "0123 4567 89AB CDEF 0123  4567 A828 3691 723D CDD4"
        );
    }
}
