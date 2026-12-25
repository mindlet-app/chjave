//! `chjave mv`: rename or move an entry, or a whole folder.
//!
//! As with `pass mv`, a place that exists, or that ends with `/`, receives
//! what moves: `chjave mv perso/notion mindlet/` gives `mindlet/notion`.
//!
//! A folder says who can read what it holds. So a move may give an entry
//! new readers, or take some away: the entry is then encrypted again. That
//! is said before, with names, and asked. A move that changes nobody asks
//! nothing.
//!
//! A shared folder has a repository of its own (`chjave space`). Going into
//! one, or out of it, is always asked: each side keeps what it already had
//! in its history, and no later change takes that back.

use chjave_core::keys::KnownKeys;
use chjave_core::share::{self, Person};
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

#[derive(Args, Debug)]
pub struct MvArgs {
    #[arg(value_name = "FROM")]
    pub from: String,

    #[arg(value_name = "TO")]
    pub to: String,

    #[arg(short, long)]
    pub yes: bool,
}

#[derive(Serialize)]
struct Report<'a> {
    from: &'a str,
    to: &'a str,
    entries: Vec<Moved<'a>>,
    readers_added: Vec<String>,
    readers_removed: Vec<String>,
    /// The spaces it left and entered, "/" for the store itself. The same
    /// twice when it stayed in its repository.
    from_space: &'a str,
    to_space: &'a str,
    sent: bool,
}

#[derive(Serialize)]
struct Moved<'a> {
    from: &'a str,
    to: &'a str,
}

pub fn run(ctx: &Ctx, args: &MvArgs) -> Outcome {
    let m = &ctx.m;
    let store = ctx.store()?;
    let from = args.from.trim_matches('/');
    // An entry and a folder may have the same name: the entry goes first,
    // `clients/` means the folder.
    let is_folder =
        places::is_folder(&store, from) && (args.from.ends_with('/') || !store.contains(from));
    let to = destination(&store, from, &args.to);
    let crossing = Crossing::of(&store, from, &to)?;

    if from == to {
        ctx.err.line(Line::mark("·").text(m.mv_same(from)));
        if ctx.json {
            ctx.print_json(&Report {
                from,
                to: &to,
                entries: Vec::new(),
                readers_added: Vec::new(),
                readers_removed: Vec::new(),
                from_space: places::word(&crossing.from),
                to_space: places::word(&crossing.to),
                sent: false,
            });
        }
        return Ok(Exit::Ok);
    }
    if is_folder && to.starts_with(&format!("{from}/")) {
        return Err(Failure::Usage(m.mv_inside_itself(from)));
    }
    let moves: Vec<(String, String)> = if is_folder {
        let prefix = format!("{from}/");
        store
            .entries()?
            .into_iter()
            .filter_map(|entry| {
                let inside = entry.path.strip_prefix(&prefix)?;
                Some((entry.path.clone(), format!("{to}/{inside}")))
            })
            .collect()
    } else if store.contains(from) {
        vec![(from.to_string(), to.clone())]
    } else {
        // The error with the close names, written for a move.
        return Err(chjave_core::Error::EntryNotFound {
            path: from.to_string(),
        }
        .into());
    };
    if let Some((_, taken)) = moves.iter().find(|(_, to)| store.contains(to)) {
        return Err(chjave_core::Error::EntryExists {
            path: taken.clone(),
        }
        .into());
    }

    let effect = Effect::of(&store, is_folder.then_some(from), &moves);
    let is_asked = effect.is_felt() || crossing.is_real();
    if is_asked {
        announce(ctx, &effect, &crossing, from, &to, moves.len(), is_folder);
        if !question::confirm(
            ctx,
            &m.mv_question(&effect.gained_names(), effect.is_felt()),
            args.yes,
        )? {
            return Ok(Exit::Error);
        }
    }

    let moves = if is_folder {
        store.rename_folder(from, &to)?
    } else {
        store.rename(from, &to)?;
        moves
    };
    // The usage notes follow, or a moved entry would look never used.
    change_usage(|usage| moves.iter().for_each(|(from, to)| usage.rename(from, to)));
    let sending = send_after_change(ctx, &store);

    if ctx.json {
        ctx.print_json(&Report {
            from,
            to: &to,
            entries: moves.iter().map(|(from, to)| Moved { from, to }).collect(),
            readers_added: names(&effect.gained),
            readers_removed: names(&effect.lost),
            from_space: places::word(&crossing.from),
            to_space: places::word(&crossing.to),
            sent: sending.sent,
        });
    }
    let mut details = String::new();
    if is_folder {
        details.push_str(&format!("{DOT}{}", m.entries(moves.len())));
    }
    if effect.encrypted_again > 0 {
        details.push_str(&format!("{DOT}{}", m.for_people(effect.after.len())));
    }
    if sending.sent {
        details.push_str(&format!("{DOT}{}", m.word_sent()));
    }
    if is_asked && !args.yes {
        ctx.err.blank();
    }
    let same_folder = parent(from) == parent(&to);
    ctx.err.line(
        Line::ok()
            .strong(m.moved(from, &to, same_folder))
            .dim(details),
    );
    if let Some(warning) = sending.warning {
        ctx.err.line(warning);
    }
    Ok(Exit::Ok)
}

/// Where `from` ends up: `to` itself, or inside it when it is a folder.
fn destination(store: &Store, from: &str, to: &str) -> String {
    let folder = to.trim_matches('/');
    let name = from.rsplit('/').next().unwrap_or(from);
    if folder.is_empty() {
        // `chjave mv perso/notion /`: out of every folder.
        name.to_string()
    } else if to.ends_with('/') || (places::is_folder(store, folder) && folder != from) {
        format!("{folder}/{name}")
    } else {
        folder.to_string()
    }
}

fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(parent, _)| parent)
}

/// The repositories on both sides of a move, "" for the one of the store.
struct Crossing {
    from: String,
    to: String,
}

impl Crossing {
    fn of(store: &Store, from: &str, to: &str) -> Result<Self, Failure> {
        let left = store.space_of(from)?.folder;
        let mut entered = store.space_of(to)?.folder;
        if !left.is_empty() && left == from {
            // A space that gets another name on this machine: it takes its
            // repository along.
            entered = left.clone();
        }
        Ok(Self {
            from: left,
            to: entered,
        })
    }

    fn is_real(&self) -> bool {
        self.from != self.to
    }
}

/// What a move does to who can read.
#[derive(Default)]
struct Effect {
    /// Who reads the entries that change hands, before and after.
    before: Vec<Person>,
    after: Vec<Person>,
    gained: Vec<Person>,
    lost: Vec<Person>,
    /// How many entries get other readers.
    encrypted_again: usize,
    /// False when the entries did not all have the same readers: `before`
    /// and `after` then hold everyone, and are not shown as a list.
    is_uniform: bool,
}

impl Effect {
    /// `folder` is the folder that moves, if one does: a list of readers
    /// inside it moves with it, and changes nothing for its entries.
    fn of(store: &Store, folder: Option<&str>, moves: &[(String, String)]) -> Self {
        let known = KnownKeys::of_gnupg();
        let readers = |path| share::readers(store, &known, path).unwrap_or_default();
        let mut effect = Self {
            is_uniform: true,
            ..Self::default()
        };
        for (from, to) in moves {
            if let Some(folder) = folder
                && let Ok((decided_by, _)) = store.folder_recipients(parent(from))
                && (decided_by == folder || decided_by.starts_with(&format!("{folder}/")))
            {
                continue;
            }
            let before = readers(from);
            let after = readers(to);
            let has = |list: &[Person], reader: &Person| {
                list.iter().any(|one| one.recipient == reader.recipient)
            };
            if before.len() == after.len() && before.iter().all(|reader| has(&after, reader)) {
                continue;
            }
            if effect.encrypted_again > 0 && (effect.before != before || effect.after != after) {
                effect.is_uniform = false;
            }
            effect.encrypted_again += 1;
            let add = |list: &mut Vec<Person>, more: &[Person], known: &[Person]| {
                for reader in more {
                    if !has(list, reader) && !has(known, reader) {
                        list.push(reader.clone());
                    }
                }
            };
            add(&mut effect.gained, &after, &before);
            add(&mut effect.lost, &before, &after);
            add(&mut effect.before, &before, &[]);
            add(&mut effect.after, &after, &[]);
        }
        effect
    }

    /// True when somebody can read more, or less, than before.
    fn is_felt(&self) -> bool {
        !self.gained.is_empty() || !self.lost.is_empty()
    }

    fn gained_names(&self) -> Vec<String> {
        names(&self.gained)
    }

    /// True when we would lose the entries ourselves.
    fn locks_us_out(&self) -> bool {
        self.lost.iter().any(|reader| reader.is_mine)
            && !self.after.iter().any(|reader| reader.is_mine)
    }
}

fn names(readers: &[Person]) -> Vec<String> {
    readers.iter().map(readers::name).collect()
}

/// Says who gains and who loses the entries, and what stays behind, before
/// anything moves.
fn announce(
    ctx: &Ctx,
    effect: &Effect,
    crossing: &Crossing,
    from: &str,
    to: &str,
    entries: usize,
    is_folder: bool,
) {
    let m = &ctx.m;
    let row = |label: &str| Line::more().dim(pad_right(label, LABELS));
    let again = effect.encrypted_again;
    let mut lines = Vec::new();
    if !effect.gained.is_empty() {
        lines.push(m.mv_gained(&effect.gained_names(), again));
    }
    if effect.locks_us_out() {
        lines.push(m.mv_locked_out(again));
    } else if !effect.lost.is_empty() {
        lines.push(m.mv_lost(&names(&effect.lost), again));
    }
    if crossing.is_real() {
        lines.push(m.mv_changes_repository(&crossing.from, &crossing.to, entries));
    }
    for (index, line) in lines.into_iter().enumerate() {
        let start = if index == 0 {
            Line::warn()
        } else {
            Line::more()
        };
        ctx.err.line(start.strong(line));
    }
    ctx.err.blank();
    ctx.err.line(
        row(m.label_path())
            .text(from)
            .dim("  →  ")
            .strong(to)
            .dim(if is_folder {
                format!("{DOT}{}", m.entries(entries))
            } else {
                String::new()
            }),
    );
    if effect.is_uniform && effect.is_felt() {
        ctx.err.line(
            row(m.label_readers())
                .text(names(&effect.before).join(", "))
                .dim("  →  ")
                .strong(names(&effect.after).join(", ")),
        );
    }
    if crossing.is_real() {
        ctx.err.blank();
        if !crossing.to.is_empty() {
            let note = m.mv_name_is_seen(&crossing.to);
            ctx.err.line(Line::more().dim(note));
        }
        let note = m.mv_leaves_its_past(&crossing.from, entries);
        ctx.err.line(Line::more().dim(note));
    } else if !effect.lost.is_empty() {
        ctx.err.blank();
        ctx.err.line(Line::more().dim(m.mv_lost_keep_the_past()));
    }
}
