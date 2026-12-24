//! `chjave show`: one entry, as a card.
//!
//! The fields are aligned whatever the order of the lines in the file. The
//! password is masked unless `--reveal` asks for it. In a pipe there is
//! nobody to read a card: `show` writes the password alone, so it replaces
//! `pass show … | head -1` in a script without changing the script.

use std::borrow::Cow;

use chjave_core::dev::{Day, Expiry};
use chjave_core::git::Commit;
use chjave_core::otp::Totp;
use chjave_core::secret::Secret;
use chjave_core::space::Event;
use chjave_core::store::Store;
use serde::Serialize;

use super::{DOT, MASK, copied_line, copy};
use crate::cli::{Field, ShowArgs};
use crate::context::{self, Ctx};
use crate::exit::{Exit, Failure, Outcome};
use crate::history::Kind;
use crate::readers::Readers;
use crate::style::{Line, Role, clean};

/// The width of the column of labels on a card.
const LABELS: usize = 15;

pub fn run(ctx: &Ctx, args: &ShowArgs) -> Outcome {
    let m = &ctx.m;
    let store = ctx.store()?;
    let secret = store.read(&args.path)?;
    ctx.remember(&args.path, &secret, true);

    if let Some(field) = args.field {
        let value = field_value(ctx, &args.path, &secret, field)?;
        if args.clip {
            let seconds = copy(ctx, &value)?;
            let what = match field {
                Field::Password => m.copied(&args.path),
                Field::Otp => m.otp_copied(&args.path),
                _ => m.field_copied(m.field_label(field), &args.path),
            };
            ctx.err.line(copied_line(what, m.cleared_in(seconds)));
        } else {
            ctx.out.raw(&value);
        }
    } else if args.clip {
        let seconds = copy(ctx, &secret.password)?;
        ctx.err
            .line(copied_line(m.copied(&args.path), m.cleared_in(seconds)));
    } else if ctx.json {
        ctx.print_json(&json(ctx, &store, &args.path, &secret, args.reveal));
    } else if !ctx.out.is_terminal() {
        ctx.out.raw(&secret.password);
    } else {
        card(ctx, &store, &args.path, &secret, args.reveal);
    }
    Ok(Exit::Ok)
}

/// One field alone, without decoration.
fn field_value<'a>(
    ctx: &Ctx,
    path: &str,
    secret: &'a Secret,
    field: Field,
) -> Result<Cow<'a, str>, Failure> {
    let missing = || Failure::message(ctx.m.no_such_field(path, field.name()));
    let filled = |value: &'a Option<String>| {
        value
            .as_deref()
            .filter(|value| !value.trim().is_empty())
            .map(Cow::Borrowed)
            .ok_or_else(missing)
    };
    match field {
        Field::Password => Ok(Cow::Borrowed(secret.password.as_str())),
        Field::Username => filled(&secret.username),
        Field::Url => filled(&secret.url),
        Field::Env => filled(&secret.env),
        Field::Expires => filled(&secret.expires),
        Field::Notes if secret.notes.is_empty() => Err(missing()),
        Field::Notes => Ok(Cow::Borrowed(secret.notes.as_str())),
        Field::Otp => {
            let uri = secret.otp_uri.as_deref().ok_or_else(|| Failure::NoOtp {
                path: path.to_string(),
            })?;
            let code = Totp::from_uri(uri)?.code_at(ctx.clock.now());
            Ok(Cow::Owned(code.code))
        }
    }
}

fn card(ctx: &Ctx, store: &Store, path: &str, secret: &Secret, reveal: bool) {
    let m = &ctx.m;
    let out = &ctx.out;
    let row = |label: &str| Line::field(2, label, LABELS);

    out.line(Line::new().strong(path));
    out.line(if reveal {
        row(m.label_password()).strong(secret.password.as_str())
    } else {
        row(m.label_password()).text(MASK)
    });
    if let Some(username) = filled(&secret.username) {
        out.line(row(m.label_username()).text(username));
    }
    if let Some(url) = filled(&secret.url) {
        out.line(row(m.label_url()).text(url));
    }
    if let Some(env) = secret.env() {
        out.line(row(m.label_env()).text(env));
    }
    if let Some(expires) = secret.expires() {
        out.line(expiry_line(ctx, row(m.label_expires()), expires));
    }
    out.line(row(m.label_otp()).text(m.yes_no(secret.has_otp())));

    if !secret.notes.is_empty() {
        if reveal {
            // The first line beside the label, the others under it.
            for (number, note) in secret.notes.lines().enumerate() {
                let label = if number == 0 { m.label_notes() } else { "" };
                out.line(row(label).text(note));
            }
        } else {
            // Notes often hold recovery codes: masked like the password.
            let count = secret.notes.lines().count();
            out.line(row(m.label_notes()).text(m.hidden_lines(count)));
        }
    }

    let files = file_names(store, path);
    if !files.is_empty() {
        let files: Vec<String> = files.iter().map(|name| clean(name)).collect();
        out.line(row(m.label_files()).text(files.join(", ")));
    }
    let readers: Vec<String> = Readers::new()
        .of(store, path)
        .iter()
        .map(|reader| reader.label().to_string())
        .collect();
    if !readers.is_empty() {
        out.line(row(m.label_readers()).text(readers.join(", ")));
    }
    if let Some(change) = last_change(store, path) {
        let date = ctx.clock.full_date(m, change.date);
        out.line(row(m.label_modified()).text(m.date_by(&date, &change.author)));
    }

    if !reveal {
        let mut hint = format!("{}{DOT}{}", m.hint_clip(), m.hint_reveal());
        if secret.has_otp() {
            hint.push_str(&format!("{DOT}{}", m.hint_otp()));
        }
        out.blank();
        out.line(Line::new().text("  ").dim(hint));
    }
}

/// The expiry and where it stands: "2027-03-01 · in 86 days", on an
/// orange badge when it is soon, on a red one once past.
pub fn expiry_line(ctx: &Ctx, line: Line, expires: &str) -> Line {
    let m = &ctx.m;
    let line = line.text(expires);
    match Expiry::of(expires, Day::from_unix(context::now())) {
        None => line,
        Some(Expiry::Later { days }) => line.dim(format!("{DOT}{}", m.expires_in(days))),
        Some(Expiry::Soon { days }) => line
            .text("  ")
            .push(Role::Warn, format!(" {} ", m.expires_in(days))),
        Some(Expiry::Expired { days }) => line
            .text("  ")
            .push(Role::Bad, format!(" {} ", m.expired_ago(days))),
    }
}

/// What `--json` prints. The keys are stable and in English. The password
/// and the notes are only there with `--reveal`; the secret behind the
/// two-factor codes is never there.
#[derive(Serialize)]
struct Card<'a> {
    path: &'a str,
    username: Option<&'a str>,
    url: Option<&'a str>,
    env: Option<&'a str>,
    expires: Option<&'a str>,
    otp: bool,
    readers: Vec<String>,
    files: Vec<String>,
    modified_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    password: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    notes: Option<&'a str>,
}

fn json<'a>(ctx: &Ctx, store: &Store, path: &'a str, secret: &'a Secret, reveal: bool) -> Card<'a> {
    Card {
        path,
        username: filled(&secret.username),
        url: filled(&secret.url),
        env: secret.env(),
        expires: secret.expires(),
        otp: secret.has_otp(),
        readers: Readers::new()
            .of(store, path)
            .iter()
            .map(|reader| reader.label().to_string())
            .collect(),
        files: file_names(store, path),
        modified_at: last_change(store, path).map(|change| ctx.clock.iso(change.date)),
        password: reveal.then_some(secret.password.as_str()),
        notes: reveal.then_some(secret.notes.as_str()),
    }
}

/// The files kept with an entry. Nothing is decrypted: their names can be
/// read in the repository.
pub fn file_names(store: &Store, path: &str) -> Vec<String> {
    let files = store.attachments(path).unwrap_or_default();
    files.into_iter().map(|file| file.name).collect()
}

fn filled(value: &Option<String>) -> Option<&str> {
    value.as_deref().filter(|value| !value.trim().is_empty())
}

/// The last change of an entry in the history of the store. Nothing is
/// decrypted: Git knows who touched the file and when.
pub fn last_change(store: &Store, path: &str) -> Option<Commit> {
    // The day its folder got a repository of its own, it was only copied
    // there. Who wrote it before is in the history of the store.
    let copied = |event: &Event| event.change().kind == Kind::Opened;
    let events = store.history(3, Some(path)).ok()?;
    let last = events.iter().position(|event| !copied(event)).unwrap_or(0);
    events.into_iter().nth(last).map(|event| event.commit)
}
