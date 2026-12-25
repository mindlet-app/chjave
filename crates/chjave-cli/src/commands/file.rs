//! `chjave file`: the files kept with an entry. A contract, a `.p8` key,
//! recovery codes.
//!
//! `ls` decrypts nothing. `add` says what does not go without saying: the
//! name of a file can be read by whoever has the repository, and Git keeps
//! every file for ever. `get` writes a file in clear where it is told to,
//! and nowhere else.

use std::ffi::OsStr;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use chjave_core::Error;
use chjave_core::attachment::{LIMIT, NewFile, WARN_FROM, check_name, free_name, suggest_name};
use chjave_core::dev::quote;
use chjave_core::keys::KnownKeys;
use chjave_core::store::{Attachment, Store};
use clap::{Args, ValueEnum};
use serde::Serialize;
use unicode_width::UnicodeWidthStr;

use super::sync::{Sending, send_after_change};
use super::{DOT, question};
use crate::context::Ctx;
use crate::exit::{Exit, Failure, Outcome};
use crate::readers;
use crate::style::{Line, clean, pad_right};

#[derive(Args, Debug)]
pub struct FileArgs {
    // The actions are listed in the translated help, not by `clap`.
    #[arg(value_enum, value_name = "ACTION", hide_possible_values = true)]
    pub action: FileAction,

    #[arg(value_name = "ENTRY")]
    pub path: String,

    /// For `add`, a file of this machine; otherwise the name of a file of
    /// the entry.
    #[arg(value_name = "FILE", required_if_eq_any = [("action", "add"), ("action", "get"), ("action", "rm")])]
    pub file: Option<PathBuf>,

    /// The name it is kept under.
    #[arg(long, value_name = "NAME")]
    pub name: Option<String>,

    #[arg(long, conflicts_with = "keep_both")]
    pub replace: bool,

    #[arg(long)]
    pub keep_both: bool,

    /// Where `get` writes: a file, a folder, or `-`.
    #[arg(short, long, value_name = "PATH")]
    pub output: Option<PathBuf>,

    #[arg(long)]
    pub force: bool,

    #[arg(short, long)]
    pub yes: bool,
}

#[derive(ValueEnum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileAction {
    Ls,
    Add,
    Get,
    Rm,
}

impl FileAction {
    /// The command as typed, to write it in a suggestion.
    pub fn verb(self) -> &'static str {
        match self {
            FileAction::Ls => "file ls",
            FileAction::Add => "file add",
            FileAction::Get => "file get",
            FileAction::Rm => "file rm",
        }
    }
}

pub fn run(ctx: &Ctx, args: &FileArgs) -> Outcome {
    refuse_other_options(ctx, args)?;
    let store = ctx.store()?;
    let path = args.path.trim_matches('/');
    let file = args.file.as_deref().unwrap_or(Path::new(""));
    match args.action {
        FileAction::Ls => list(ctx, &store, path),
        FileAction::Add => add(ctx, &store, path, file, args),
        FileAction::Get => get(ctx, &store, path, &file.to_string_lossy(), args),
        FileAction::Rm => remove(ctx, &store, path, &file.to_string_lossy(), args),
    }
}

/// An option that would do nothing is a mistake: said, not ignored.
fn refuse_other_options(ctx: &Ctx, args: &FileArgs) -> Result<(), Failure> {
    use FileAction::{Add, Get, Rm};
    let given = [
        ("--name", args.name.is_some(), Add),
        ("--replace", args.replace, Add),
        ("--keep-both", args.keep_both, Add),
        ("--output", args.output.is_some(), Get),
        ("--force", args.force, Get),
        ("--yes", args.yes, Rm),
    ];
    let wrong = given
        .iter()
        .find(|(_, is_given, action)| *is_given && *action != args.action);
    match wrong {
        Some((option, _, action)) => Err(Failure::Usage(
            ctx.m.file_wrong_option(option, action.verb()),
        )),
        None if args.action == FileAction::Ls && args.file.is_some() => {
            Err(Failure::Usage(ctx.m.file_ls_takes_an_entry().to_string()))
        }
        None => Ok(()),
    }
}

// ------------------------------------------------------------------- ls

#[derive(Serialize)]
struct FileJson {
    name: String,
    /// Of the encrypted file, in bytes.
    encrypted_size: u64,
    added_at: Option<String>,
    added_by: Option<String>,
}

fn list(ctx: &Ctx, store: &Store, path: &str) -> Outcome {
    let m = &ctx.m;
    let files = store.attachments(path)?;
    if !ctx.json && !ctx.out.is_terminal() {
        for file in &files {
            ctx.out.raw(&file.name);
        }
        return Ok(Exit::Ok);
    }
    let changes: Vec<_> = files
        .iter()
        .map(|file| store.attachment_change(path, &file.name).ok().flatten())
        .collect();
    if ctx.json {
        let list: Vec<FileJson> = files
            .into_iter()
            .zip(changes)
            .map(|(file, change)| FileJson {
                name: file.name,
                encrypted_size: file.size,
                added_at: change.as_ref().map(|change| ctx.clock.iso(change.date)),
                added_by: change.map(|change| change.author),
            })
            .collect();
        ctx.print_json(&list);
        return Ok(Exit::Ok);
    }
    if files.is_empty() {
        ctx.err.line(Line::mark("·").text(m.file_none(path)));
        ctx.err.line(
            Line::more()
                .dim(m.file_to_add_one())
                .text(format!("chjave file add {} …", quote(path))),
        );
        return Ok(Exit::Ok);
    }
    let names: Vec<String> = files.iter().map(|file| clean(&file.name)).collect();
    let sizes: Vec<String> = files.iter().map(|file| m.file_size(file.size)).collect();
    let widest = |texts: &[String]| texts.iter().map(|text| text.width()).max().unwrap_or(0);
    let (name_width, size_width) = (widest(&names), widest(&sizes));
    ctx.out.line(Line::new().strong(path));
    for ((name, size), change) in names.iter().zip(&sizes).zip(&changes) {
        let line = Line::new()
            .text(format!("  {}", pad_right(name, name_width + 2)))
            .dim(pad_right(size, size_width + 2));
        ctx.out.line(match change {
            Some(change) => {
                let date = ctx.clock.full_date(m, change.date);
                line.dim(m.date_by(&date, &clean(&change.author)))
            }
            None => line,
        });
    }
    Ok(Exit::Ok)
}

// ------------------------------------------------------------------ add

#[derive(Serialize)]
struct ChangedJson<'a> {
    path: &'a str,
    name: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    replaced: Option<bool>,
    sent: bool,
}

fn add(ctx: &Ctx, store: &Store, path: &str, source: &Path, args: &FileArgs) -> Outcome {
    let m = &ctx.m;
    // Before anything is asked or read: the entry, then the file.
    let there: Vec<String> = store
        .attachments(path)?
        .into_iter()
        .map(|file| file.name)
        .collect();
    let shown = source.display().to_string();
    let metadata = fs::metadata(source)
        .map_err(|error| Failure::with_detail(m.file_cannot_read(&shown), error.to_string()))?;
    if !metadata.is_file() {
        return Err(Failure::message(m.file_not_a_file(&shown)));
    }
    let size = metadata.len();
    if size > LIMIT {
        return Err(Error::AttachmentTooBig { size }.into());
    }
    if size >= WARN_FROM {
        ctx.err
            .line(Line::warn().strong(m.file_is_big(&m.file_size(size))));
        ctx.err.line(Line::more().text(m.file_kept_for_ever()));
        if ctx.can_ask() && !question::ask_yes(ctx, m.file_add_anyway(), false)? {
            return nothing_changed(ctx);
        }
    }

    let name = choose_name(ctx, source, args)?;
    let is_taken = free_name(&name, &there) != name;
    let (name, replace) = if !is_taken || args.replace {
        (name, args.replace)
    } else if args.keep_both {
        (free_name(&name, &there), false)
    } else if ctx.can_ask() {
        let other = free_name(&name, &there);
        ctx.err
            .line(Line::warn().strong(m.file_name_is_taken(path, &name)));
        for (number, choice) in [
            m.file_choice_replace().to_string(),
            m.file_choice_keep_both(&other),
            m.file_choice_nothing().to_string(),
        ]
        .iter()
        .enumerate()
        {
            ctx.err
                .line(Line::more().text(format!("{}  {choice}", number + 1)));
        }
        match question::ask_number(ctx, m.file_what_to_do(), 3)? {
            1 => (name, true),
            2 => (other, false),
            _ => return nothing_changed(ctx),
        }
    } else {
        return Err(Error::AttachmentExists { name }.into());
    };

    let mut file = NewFile::read(source, &name).map_err(|error| match error {
        Error::Io(error) => Failure::with_detail(m.file_cannot_read(&shown), error.to_string()),
        error => error.into(),
    })?;
    file.replace = replace;
    store.attach(path, &[file])?;
    let replaced = is_taken && replace;
    let title = if replaced {
        m.file_replaced(&name, path)
    } else {
        m.file_added(&name, path)
    };
    if !ctx.can_ask() {
        // Nobody was asked about the name: said all the same.
        ctx.err.line(Line::more().dim(m.file_name_is_readable()));
    }
    done(ctx, store, path, &name, Some(replaced), &title)
}

/// The name a file is kept under: the one given, or its own, which a person
/// may change once told that others will read it.
fn choose_name(ctx: &Ctx, source: &Path, args: &FileArgs) -> Result<String, Failure> {
    let m = &ctx.m;
    if let Some(name) = &args.name {
        return Ok(check_name(name)?);
    }
    let own = source
        .file_name()
        .unwrap_or(OsStr::new(""))
        .to_string_lossy();
    if !ctx.can_ask() {
        return Ok(check_name(&own)?);
    }
    let own = suggest_name(&own);
    ctx.err.line(Line::more().text(m.file_name_is_readable()));
    loop {
        let typed = question::ask(ctx, m.file_name_question(), &format!("[{own}]"))?;
        if typed.trim().is_empty() {
            return Ok(own);
        }
        match check_name(&typed) {
            Ok(name) => return Ok(name),
            Err(_) => ctx.err.line(Line::warn().text(m.file_name_rule())),
        }
    }
}

// ------------------------------------------------------------------ get

#[derive(Serialize)]
struct SavedJson<'a> {
    path: &'a str,
    name: &'a str,
    output: String,
}

fn get(ctx: &Ctx, store: &Store, path: &str, name: &str, args: &FileArgs) -> Outcome {
    let m = &ctx.m;
    let file = store.attachment(path, name)?;
    let is_stdout = match &args.output {
        Some(output) => output.as_os_str() == "-",
        None if ctx.out.is_terminal() => {
            return Err(Failure::Usage(m.file_say_where(path, &file.name)));
        }
        None => true,
    };
    if is_stdout {
        let content = store.read_attachment(path, &file.name)?;
        if ctx.out.is_terminal() && !is_plain_text(&content) {
            return Err(Failure::Usage(m.file_is_binary(path, &file.name)));
        }
        // The reader may stop early (`| head`): that is not an error.
        let mut out = io::stdout().lock();
        let _ = out.write_all(&content).and_then(|()| out.flush());
        return Ok(Exit::Ok);
    }
    let output = destination(args.output.as_deref().unwrap_or(Path::new(".")), &file);
    if output.is_dir() {
        return Err(Failure::message(
            m.file_not_a_file(&output.display().to_string()),
        ));
    }
    let shown = output.display().to_string();
    store
        .save_attachment(path, &file.name, &output, args.force)
        .map_err(|error| match error {
            Error::Io(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                Failure::with_detail(m.file_output_exists(&shown), m.file_use_force())
            }
            Error::Io(error) => {
                Failure::with_detail(m.file_cannot_write(&shown), error.to_string())
            }
            error => error.into(),
        })?;
    if ctx.json {
        ctx.print_json(&SavedJson {
            path,
            name: &file.name,
            output: shown,
        });
        return Ok(Exit::Ok);
    }
    ctx.err
        .line(Line::ok().strong(m.file_saved(&clean(&file.name), &shown)));
    ctx.err.line(Line::more().dim(m.file_now_in_clear()));
    Ok(Exit::Ok)
}

/// In a folder, the file takes its own name. One made without Chjave may
/// have a name that is not safe on a disk.
fn destination(output: &Path, file: &Attachment) -> PathBuf {
    if output.is_dir() {
        output.join(suggest_name(&file.name))
    } else {
        output.to_path_buf()
    }
}

/// Text that a terminal shows as it is. The rest could change its colours,
/// its title, or what it already shows.
fn is_plain_text(content: &[u8]) -> bool {
    std::str::from_utf8(content).is_ok_and(|text| {
        text.chars()
            .all(|c| !c.is_control() || matches!(c, '\n' | '\r' | '\t'))
    })
}

// ------------------------------------------------------------------- rm

fn remove(ctx: &Ctx, store: &Store, path: &str, name: &str, args: &FileArgs) -> Outcome {
    let m = &ctx.m;
    let file = store.attachment(path, name)?;
    let name = clean(&file.name);
    if !args.yes {
        let others = readers::others(store, &KnownKeys::of_gnupg(), path);
        ctx.err
            .line(Line::warn().strong(m.file_will_delete(&name, path, &others)));
        let has_history = store
            .space_of(path)
            .is_ok_and(|space| space.repository.exists());
        ctx.err.line(if has_history {
            Line::more().text(m.file_history_keeps())
        } else {
            Line::more().strong(m.rm_no_way_back())
        });
    }
    if !question::confirm(ctx, &m.rm_question(&name), args.yes)? {
        return Ok(Exit::Error);
    }
    store.detach(path, &file.name)?;
    done(ctx, store, path, &file.name, None, &m.rm_done(&name))
}

// --------------------------------------------------------------- shared

fn nothing_changed(ctx: &Ctx) -> Outcome {
    ctx.err.line(Line::new().dim(ctx.m.nothing_changed()));
    Ok(Exit::Error)
}

/// Sends the change, and says so.
fn done(
    ctx: &Ctx,
    store: &Store,
    path: &str,
    name: &str,
    replaced: Option<bool>,
    title: &str,
) -> Outcome {
    let Sending { sent, warning } = send_after_change(ctx, store);
    if ctx.json {
        ctx.print_json(&ChangedJson {
            path,
            name,
            replaced,
            sent,
        });
    }
    let details = if sent {
        format!("{DOT}{}", ctx.m.word_sent())
    } else {
        String::new()
    };
    ctx.err.line(Line::ok().strong(title).dim(details));
    if let Some(warning) = warning {
        ctx.err.line(warning);
    }
    Ok(Exit::Ok)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_text_goes_to_a_terminal() {
        assert!(is_plain_text("codes:\n\t1234 é\r\n".as_bytes()));
        assert!(is_plain_text(b""));
        assert!(!is_plain_text(b"%PDF\0"));
        assert!(!is_plain_text(b"\xff\xfe"));
        // An escape sequence is text, but not one to show.
        assert!(!is_plain_text(b"\x1b]0;title\x07"));
    }
}
