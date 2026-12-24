//! `chjave edit`: change an entry.
//!
//! As for `add`, two ways and one result:
//! - without any option, the entry opens as a card whose fields can be
//!   changed (`card.rs`);
//! - with options, only what they name changes, and nothing is asked:
//!   `chjave edit mindlet/ovh --user ops@example.com --gen`. An empty value
//!   (`--url ''`) takes the field away.
//!
//! A secret is never read from an option: the password, the two-factor
//! secret and the notes come from the standard input.
//!
//! The history says which fields changed, never their values.

mod card;

use std::io::{self, BufRead, IsTerminal};

use chjave_core::dev::{Day, is_variable_name};
use chjave_core::generate::generate;
use chjave_core::otp;
use chjave_core::secret::Secret;
use chjave_core::store::Store;
use clap::Args;
use serde::Serialize;

use self::card::Card;
use super::add::ask;
use super::add::form::Progress;
use super::sync::send_after_change;
use super::{DOT, copy, recipe};
use crate::cli::RecipeArgs;
use crate::context::Ctx;
use crate::exit::{Exit, Failure, Outcome};
use crate::readers::Readers;
use crate::style::Line;

#[derive(Args, Debug)]
pub struct EditArgs {
    #[arg(value_name = "PATH")]
    pub path: String,

    #[arg(long, visible_alias = "username", value_name = "NAME")]
    pub user: Option<String>,

    #[arg(long, value_name = "ADDRESS")]
    pub url: Option<String>,

    #[arg(long)]
    pub r#gen: bool,

    #[arg(
        long,
        conflicts_with_all = ["gen", "length", "no_symbols", "no_digits", "no_lookalikes", "pin"]
    )]
    pub password_stdin: bool,

    #[arg(long)]
    pub otp_stdin: bool,

    #[arg(long, conflicts_with = "otp_stdin")]
    pub no_otp: bool,

    #[arg(long, value_name = "NAME")]
    pub env: Option<String>,

    #[arg(long, value_name = "DATE")]
    pub expires: Option<String>,

    /// Every line left on the standard input, in place of the notes.
    #[arg(long)]
    pub notes_stdin: bool,

    #[command(flatten)]
    pub recipe: RecipeArgs,

    #[arg(short, long)]
    pub clip: bool,
}

impl EditArgs {
    /// `--gen`, or a recipe: asking for 32 characters is asking for a new
    /// password, as with `add`.
    fn generates(&self) -> bool {
        let recipe = &self.recipe;
        self.r#gen
            || recipe.length.is_some()
            || recipe.pin.is_some()
            || recipe.no_symbols
            || recipe.no_digits
            || recipe.no_lookalikes
    }

    fn reads_input(&self) -> bool {
        self.password_stdin || self.otp_stdin || self.notes_stdin
    }

    /// True when the options say what to change: no question then.
    fn says_what(&self) -> bool {
        self.generates()
            || self.reads_input()
            || self.no_otp
            || [&self.user, &self.url, &self.env, &self.expires]
                .iter()
                .any(|value| value.is_some())
    }
}

/// What `--json` prints: which fields changed, never their values.
#[derive(Serialize)]
struct Report<'a> {
    path: &'a str,
    changed: &'a [&'a str],
    sent: bool,
}

pub fn run(ctx: &Ctx, args: &EditArgs) -> Outcome {
    let m = &ctx.m;
    let store = ctx.store()?;
    check(ctx, args)?;

    let old = store.read(&args.path)?;
    if is_key_file(&old) {
        return Err(Failure::Message {
            text: m.edit_key_file(&args.path),
            detail: Some(m.edit_key_file_why().to_string()),
            exit: Exit::Error,
        });
    }
    let scripted = args.says_what();
    let new = if scripted {
        from_options(ctx, args, &old)?
    } else {
        match from_card(ctx, &store, args, &old)? {
            Some(new) => new,
            None => return Ok(Exit::Error),
        }
    };

    let changed = new.changed_fields(&old);
    let mut sent = false;
    let mut warning = None;
    if changed.is_empty() {
        if !ctx.json {
            ctx.err.line(Line::mark("·").text(m.edit_same(&args.path)));
        }
    } else {
        store.update(&args.path, &new, &changed)?;
        ctx.remember(&args.path, &new, false);
        let sending = send_after_change(ctx, &store);
        sent = sending.sent;
        warning = sending.warning;
        let names: Vec<&str> = changed.iter().map(|field| m.changed_field(field)).collect();
        let mut details = format!("{DOT}{}", names.join(", "));
        if sent {
            details.push_str(&format!("{DOT}{}", m.word_sent()));
        }
        if !scripted {
            ctx.err.blank();
        }
        ctx.err
            .line(Line::ok().strong(m.edited(&args.path)).dim(details));
    }

    // From the card, a new password goes to the clipboard, ready to paste
    // into the site. A script only gets it there if it asks (`-c`).
    let is_new = changed.contains(&"password");
    if args.clip || (!scripted && is_new) {
        match copy(ctx, &new.password) {
            Ok(seconds) => {
                ctx.remember(&args.path, &new, true);
                let what = if is_new {
                    m.edit_new_password_copied()
                } else {
                    m.add_password_copied()
                };
                ctx.err
                    .line(Line::more().dim(format!("{what}{DOT}{}", m.cleared_in(seconds))));
            }
            // The change is saved: a clipboard problem is only a warning.
            Err(_) => ctx.err.line(Line::warn().text(m.clipboard_failed())),
        }
    }
    if !changed.is_empty() && ctx.err.is_terminal() && has_history(&store) {
        ctx.err.line(
            Line::more()
                .dim(m.edit_kept_in_history())
                .text(format!("chjave log {}", args.path)),
        );
    }
    if let Some(warning) = warning {
        ctx.err.line(warning);
    }
    if ctx.json {
        ctx.print_json(&Report {
            path: &args.path,
            changed: &changed,
            sent,
        });
    }
    Ok(Exit::Ok)
}

/// Refuses what cannot work before anything is decrypted.
fn check(ctx: &Ctx, args: &EditArgs) -> Result<(), Failure> {
    let m = &ctx.m;
    if !args.says_what() && !ctx.can_ask() {
        return Err(Failure::Usage(m.edit_nothing_said(&args.path)));
    }
    if let Some(name) = args.env.as_deref().map(str::trim)
        && !name.is_empty()
        && !is_variable_name(name)
    {
        return Err(Failure::Usage(m.bad_variable_name(name)));
    }
    if let Some(day) = args.expires.as_deref().map(str::trim)
        && !day.is_empty()
        && Day::parse(day).is_none()
    {
        return Err(Failure::Usage(m.bad_day(day)));
    }
    if args.reads_input() && io::stdin().is_terminal() {
        return Err(Failure::Usage(m.edit_stdin_is_terminal()));
    }
    Ok(())
}

/// A key file or a JSON credential, added with `--from-file`: it has no
/// fields, and a line written among its own would break it.
fn is_key_file(secret: &Secret) -> bool {
    let first = secret.password.trim();
    first.starts_with("-----BEGIN ") || (first.starts_with('{') && !secret.notes.is_empty())
}

/// The entry with what the options change.
fn from_options(ctx: &Ctx, args: &EditArgs, old: &Secret) -> Result<Secret, Failure> {
    let m = &ctx.m;
    let mut new = old.clone();
    // An empty value takes the field away.
    let filled = |value: &str| Some(value.trim().to_string()).filter(|value| !value.is_empty());
    for (value, field) in [
        (&args.user, &mut new.username),
        (&args.url, &mut new.url),
        (&args.env, &mut new.env),
        (&args.expires, &mut new.expires),
    ] {
        if let Some(value) = value {
            *field = filled(value);
        }
    }
    if args.no_otp {
        new.otp_uri = None;
    }

    // In a fixed order: the password, the two-factor secret, the notes.
    let mut input = io::stdin().lock().lines();
    let mut next_line = || input.next().and_then(Result::ok).unwrap_or_default();
    if args.password_stdin {
        let line = next_line();
        if line.is_empty() {
            return Err(Failure::Usage(m.add_empty_password()));
        }
        new.password = line;
    } else if args.generates() {
        new.password = generate(&recipe(&args.recipe)).password.clone();
    }
    if args.otp_stdin {
        // Checked now: a wrong secret would only fail the day the code is
        // needed.
        let name = args.path.rsplit('/').next().unwrap_or_default();
        new.otp_uri = Some(otp::address(&next_line(), name)?);
    }
    if args.notes_stdin {
        new.notes = input
            .map_while(Result::ok)
            .collect::<Vec<_>>()
            .join("\n")
            .trim()
            .to_string();
    }
    Ok(new)
}

/// The entry as changed on the terminal. `None` when the person gave up:
/// nothing was written.
fn from_card(
    ctx: &Ctx,
    store: &Store,
    args: &EditArgs,
    old: &Secret,
) -> Result<Option<Secret>, Failure> {
    let m = &ctx.m;
    let readers: Vec<String> = Readers::new()
        .of(store, &args.path)
        .iter()
        .map(|reader| reader.label().to_string())
        .collect();
    let mut card = Card::new(m, &args.path, &readers, old, recipe(&args.recipe));
    let progress = ask::fill(&mut card, ctx.err.paint())
        .map_err(|error| Failure::with_detail(m.unexpected(), error.to_string()))?;
    match progress {
        Progress::Done => Ok(Some(card.secret())),
        Progress::Interrupted => Err(Failure::Quiet(Exit::Interrupted)),
        Progress::Cancelled | Progress::Continue => {
            ctx.err.line(Line::new().dim(m.add_cancelled()));
            Ok(None)
        }
    }
}

/// True when the versions of an entry are kept.
fn has_history(store: &Store) -> bool {
    store
        .repository()
        .is_ok_and(|repository| repository.exists())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_file_is_recognised() {
        assert!(is_key_file(&Secret::parse(
            "-----BEGIN PRIVATE KEY-----\nMIGTAgEAMBMG\n-----END PRIVATE KEY-----\n"
        )));
        assert!(is_key_file(&Secret::parse(
            "{\n  \"type\": \"service_account\"\n}\n"
        )));
        // A password may well start with a brace.
        assert!(!is_key_file(&Secret::parse("{x9!pQ\nusername: ada\n")));
    }
}
