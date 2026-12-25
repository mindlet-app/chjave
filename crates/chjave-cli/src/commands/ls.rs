//! `chjave ls`: the tree of `pass`, with three things more.
//!
//! The number of entries, who a folder is shared with, and `2fa` on the
//! entries known to have a code. The order is alphabetical, so it never
//! moves; the order of use belongs to the selector. In a pipe, `ls` writes
//! one path per line.
//!
//! Nothing is decrypted. `2fa` comes from the usage notes: it is known
//! only for entries that were opened once.

use std::collections::BTreeMap;

use chjave_core::keys::KnownKeys;
use chjave_core::store::{Entry, Store};
use chjave_core::usage::Usage;
use serde::Serialize;
use unicode_width::UnicodeWidthStr;

use crate::cli::LsArgs;
use crate::context::{self, Ctx};
use crate::exit::{Exit, Failure, Outcome};
use crate::readers;
use crate::style::{Line, pad_right};

/// Where the `2fa` column starts at the least: as in the mockup, 22
/// columns after the start of a name two levels deep.
const MARK_COLUMN: usize = 30;

#[derive(Serialize)]
struct EntryJson<'a> {
    path: &'a str,
    /// `null` when the entry was never opened: nobody knows yet.
    otp: Option<bool>,
}

pub fn run(ctx: &Ctx, args: &LsArgs) -> Outcome {
    let m = &ctx.m;
    let store = ctx.store()?;
    let folder = args
        .folder
        .as_deref()
        .map(|folder| folder.trim_matches('/'));

    let mut entries = store.entries()?;
    if let Some(folder) = folder.filter(|folder| !folder.is_empty()) {
        let prefix = format!("{folder}/");
        entries.retain(|entry| entry.path.starts_with(&prefix));
        if entries.is_empty() {
            return Err(Failure::not_found(m.no_such_folder(folder)));
        }
    }
    let usage = context::load_usage();

    if ctx.json {
        let list: Vec<EntryJson> = entries
            .iter()
            .map(|entry| EntryJson {
                path: &entry.path,
                otp: usage.record(&entry.path).and_then(|record| record.has_otp),
            })
            .collect();
        ctx.print_json(&list);
    } else if !ctx.out.is_terminal() {
        for entry in &entries {
            ctx.out.raw(&entry.path);
        }
    } else {
        let base = folder.filter(|folder| !folder.is_empty()).unwrap_or("");
        for line in tree(ctx, &store, &entries, base, &usage) {
            ctx.out.line(line);
        }
    }
    Ok(Exit::Ok)
}

/// A folder of the tree: its sub-folders and its own entries, by name.
#[derive(Default)]
struct Folder {
    folders: BTreeMap<String, Folder>,
    entries: BTreeMap<String, String>,
}

impl Folder {
    /// Files `entry` under the folders named by `parts`.
    fn insert(&mut self, parts: &[&str], entry: &Entry) {
        match parts {
            [] => {}
            [name] => {
                self.entries.insert(name.to_string(), entry.path.clone());
            }
            [folder, rest @ ..] => self
                .folders
                .entry(folder.to_string())
                .or_default()
                .insert(rest, entry),
        }
    }

    /// How many entries live here and below.
    fn count(&self) -> usize {
        self.entries.len() + self.folders.values().map(Folder::count).sum::<usize>()
    }

    /// The widest "indent + name" among the entries, to align `2fa`.
    fn widest(&self, depth: usize) -> usize {
        let own = self.entries.keys().map(|name| depth * 4 + name.width());
        let below = self.folders.values().map(|folder| folder.widest(depth + 1));
        own.chain(below).max().unwrap_or(0)
    }
}

/// What the drawing of the tree needs at every level.
struct Drawing<'a> {
    ctx: &'a Ctx,
    store: &'a Store,
    usage: &'a Usage,
    known: KnownKeys,
    mark_column: usize,
    lines: Vec<Line>,
}

fn tree(ctx: &Ctx, store: &Store, entries: &[Entry], base: &str, usage: &Usage) -> Vec<Line> {
    let m = &ctx.m;
    let mut root = Folder::default();
    for entry in entries {
        let below_base = entry
            .path
            .strip_prefix(base)
            .unwrap_or(&entry.path)
            .trim_start_matches('/');
        let parts: Vec<&str> = below_base.split('/').collect();
        root.insert(&parts, entry);
    }

    let mut drawing = Drawing {
        ctx,
        store,
        usage,
        known: KnownKeys::of_gnupg(),
        mark_column: MARK_COLUMN.max(root.widest(1) + 2),
        lines: Vec::new(),
    };

    let mut place = context::tilde(store.root());
    if !base.is_empty() {
        place.push_str(&format!("/{base}"));
    }
    let shared_with = readers::others(store, &drawing.known, &inside(base));
    let mut head = Line::new()
        .text(place)
        .dim(format!(" · {}", m.entries(entries.len())));
    if !shared_with.is_empty() {
        head = head.dim(format!(" · {}", m.shared_with(&shared_with)));
    }
    drawing.lines.push(head);
    drawing.folder(&root, base, "", &shared_with);
    drawing.lines
}

/// A path that would sit inside `folder`: this is how the core is asked
/// who a folder is encrypted for.
fn inside(folder: &str) -> String {
    if folder.is_empty() {
        "x".to_string()
    } else {
        format!("{folder}/x")
    }
}

impl Drawing<'_> {
    /// Draws what `folder` holds. `indent` is what the lines above already
    /// drew at the left; `parent_shared` is who the parent is shared with,
    /// so that only a change is said.
    fn folder(&mut self, folder: &Folder, path: &str, indent: &str, parent_shared: &[String]) {
        let m = &self.ctx.m;
        // Folders and entries together, by name, as `pass` shows them.
        let mut names: Vec<(&String, bool)> = folder
            .folders
            .keys()
            .map(|name| (name, true))
            .chain(folder.entries.keys().map(|name| (name, false)))
            .collect();
        names.sort();

        let last_index = names.len().saturating_sub(1);
        for (index, (name, is_folder)) in names.into_iter().enumerate() {
            let last = index == last_index;
            let branch = if last { "└── " } else { "├── " };
            let line = Line::new().dim(format!("{indent}{branch}"));

            if is_folder {
                let sub = &folder.folders[name];
                let sub_path = if path.is_empty() {
                    name.clone()
                } else {
                    format!("{path}/{name}")
                };
                let shared = readers::others(self.store, &self.known, &inside(&sub_path));
                let mut line = line
                    .strong(name.as_str())
                    .dim(format!(" · {}", sub.count()));
                if !shared.is_empty() && shared != parent_shared {
                    line = line.dim(format!(" · {}", m.shared_with(&shared)));
                }
                self.lines.push(line);
                let deeper = format!("{indent}{}", if last { "    " } else { "│   " });
                self.folder(sub, &sub_path, &deeper, &shared);
            } else {
                let entry_path = &folder.entries[name];
                let has_otp = self
                    .usage
                    .record(entry_path)
                    .and_then(|record| record.has_otp)
                    .unwrap_or(false);
                let line = if has_otp {
                    let room = self.mark_column.saturating_sub(line.width());
                    line.text(pad_right(name, room)).dim("2fa")
                } else {
                    line.text(name.as_str())
                };
                self.lines.push(line);
            }
        }
    }
}
