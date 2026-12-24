//! `chjave add`: a new entry.
//!
//! Two ways, one result:
//! - on a terminal, five questions (`form.rs`, `ask.rs`);
//! - in a script, everything from options, without a single question:
//!   `chjave add mindlet/sentry --user ops@example.com --gen`
//!   (clig.dev: never make a question mandatory).
//!
//! The password is generated unless told otherwise. A secret is never read
//! from an option, where every user of the machine could see it in the
//! list of processes: it comes from the standard input
//! (`--password-stdin`, `--otp-stdin`).
//!
//! Once the entry is encrypted and committed, Chjave tries to sync. One
//! line then says what happened: added, for whom, sent.

pub mod ask;
pub mod form;

use std::io::{self, BufRead, IsTerminal};

use chjave_core::dev::{Day, is_variable_name};
use chjave_core::generate::generate;
use chjave_core::otp::Totp;
use chjave_core::secret::Secret;
use chjave_core::store::Store;

use self::ask::Screen;
use self::form::{Form, Key, Knowledge, Progress};
use super::sync::send_after_change;
use super::{DOT, copy, recipe};
use crate::cli::AddArgs;
use crate::context::Ctx;
use crate::exit::{Exit, Failure, Outcome};
use crate::messages::Messages;
use crate::readers::Readers;
use crate::style::Line;

pub fn run(ctx: &Ctx, args: &AddArgs) -> Outcome {
    let m = &ctx.m;
    let store = ctx.store()?;

    if let Some(file) = &args.from_file {
        return add_file(ctx, &store, args, file);
    }
    check_dev_options(ctx, args)?;
    // Any option that settles the password means "no question". A secret
    // for developers is pasted, not answered: it is scripted too.
    let scripted = args.r#gen
        || args.password_stdin
        || args.otp_stdin
        || args.env.is_some()
        || args.expires.is_some()
        || !ctx.can_ask();
    let (path, secret) = if scripted {
        from_options(ctx, &store, args)?
    } else {
        match from_questions(ctx, &store, args)? {
            Some(answers) => answers,
            None => return Ok(Exit::Error),
        }
    };

    store.add(&path, &secret)?;
    ctx.remember(&path, &secret, false);
    let sending = send_after_change(ctx, &store);

    let readers: Vec<String> = Readers::new()
        .of(&store, &path)
        .iter()
        .map(|reader| reader.label().to_string())
        .collect();
    let mut details = String::new();
    if !readers.is_empty() {
        details.push_str(&format!("{DOT}{}", m.encrypted_for(&readers)));
    }
    if sending.sent {
        details.push_str(&format!("{DOT}{}", m.word_sent()));
    }
    if !scripted {
        ctx.err.blank();
    }
    ctx.err.line(Line::ok().strong(m.added(&path)).dim(details));

    // After the questions the password is copied, ready to paste into the
    // site. A script only gets it in the clipboard if it asks (`-c`).
    if !scripted || args.clip {
        match copy(ctx, &secret.password) {
            Ok(seconds) => {
                ctx.remember(&path, &secret, true);
                ctx.err.line(Line::more().dim(format!(
                    "{}{DOT}{}",
                    m.add_password_copied(),
                    m.cleared_in(seconds)
                )));
            }
            // The entry is saved: a clipboard problem is only a warning.
            Err(_) => ctx.err.line(Line::warn().text(m.clipboard_failed())),
        }
    }
    if let Some(warning) = sending.warning {
        ctx.err.line(warning);
    }
    Ok(Exit::Ok)
}

/// `--from-file`: the entry is the file, byte for byte. What a key file
/// needs, given by `chjave run` with `chjave://PATH?file`. Read from a path,
/// never from an option: nothing secret shows in the list of processes.
fn add_file(ctx: &Ctx, store: &Store, args: &AddArgs, file: &std::path::Path) -> Outcome {
    let m = &ctx.m;
    let path = args
        .path
        .clone()
        .ok_or_else(|| Failure::Usage(m.add_path_missing()))?;
    if let Some(reason) = refuse_path(store, &path) {
        return Err(reason);
    }
    let text = zeroize::Zeroizing::new(std::fs::read_to_string(file).map_err(|error| {
        Failure::with_detail(
            m.env_file_unreadable(&file.display().to_string()),
            error.to_string(),
        )
    })?);
    if text.trim().is_empty() {
        return Err(Failure::Usage(m.add_empty_password()));
    }
    store.add_text(&path, &text)?;
    let sending = send_after_change(ctx, store);
    let mut details = format!("{DOT}{}", m.file_kept_as_is());
    if sending.sent {
        details.push_str(&format!("{DOT}{}", m.word_sent()));
    }
    ctx.err.line(Line::ok().strong(m.added(&path)).dim(details));
    ctx.err.line(
        Line::more()
            .dim(m.file_reference_hint())
            .text(format!("NAME=chjave://{path}?file")),
    );
    if let Some(warning) = sending.warning {
        ctx.err.line(warning);
    }
    Ok(Exit::Ok)
}

/// `--env` must be a name a shell accepts, `--expires` a day it can count.
fn check_dev_options(ctx: &Ctx, args: &AddArgs) -> Result<(), Failure> {
    if let Some(name) = &args.env
        && !is_variable_name(name)
    {
        return Err(Failure::Usage(ctx.m.bad_variable_name(name)));
    }
    if let Some(day) = &args.expires
        && Day::parse(day).is_none()
    {
        return Err(Failure::Usage(ctx.m.bad_day(day)));
    }
    Ok(())
}

/// The entry described by the options alone.
fn from_options(ctx: &Ctx, store: &Store, args: &AddArgs) -> Result<(String, Secret), Failure> {
    let m = &ctx.m;
    let path = args
        .path
        .clone()
        .ok_or_else(|| Failure::Usage(m.add_path_missing()))?;
    // Refuse a bad or taken name before reading or generating anything.
    if let Some(reason) = refuse_path(store, &path) {
        return Err(reason);
    }

    let wants_input = args.password_stdin || args.otp_stdin;
    if wants_input && io::stdin().is_terminal() {
        return Err(Failure::Usage(m.add_stdin_is_terminal()));
    }
    let mut input = io::stdin().lock().lines();
    let mut next_line = || input.next().and_then(Result::ok).unwrap_or_default();

    let password = if args.password_stdin {
        let line = next_line();
        if line.is_empty() {
            return Err(Failure::Usage(m.add_empty_password()));
        }
        line
    } else {
        generate(&recipe(&args.recipe)).password.clone()
    };
    let otp_uri = if args.otp_stdin {
        let line = next_line().trim().to_string();
        // Checked now: a wrong address would only fail months later, the
        // day the code is needed.
        Totp::from_uri(&line)?;
        Some(line)
    } else {
        None
    };

    let secret = Secret {
        password,
        username: args.user.clone(),
        url: args.url.clone(),
        otp_uri,
        env: args.env.clone(),
        expires: args.expires.clone(),
        notes: String::new(),
    };
    Ok((path, secret))
}

/// The entry as answered on the terminal. `None` when the person gave up:
/// nothing was written.
fn from_questions(
    ctx: &Ctx,
    store: &Store,
    args: &AddArgs,
) -> Result<Option<(String, Secret)>, Failure> {
    let m = &ctx.m;
    let mut form = Form::new(recipe(&args.recipe), folders(store));
    form.path = args.path.clone().unwrap_or_default();
    form.username = args.user.clone().unwrap_or_default();
    form.url = args.url.clone().unwrap_or_default();

    let mut knowledge = StoreKnowledge {
        m,
        store,
        readers: Readers::new(),
    };
    let mut questions = Questions {
        form: &mut form,
        knowledge: &mut knowledge,
        m,
    };
    let progress = ask::fill(&mut questions, ctx.err.paint())
        .map_err(|error| Failure::with_detail(m.unexpected(), error.to_string()))?;
    match progress {
        Progress::Done => Ok(Some((form.path.clone(), form.secret()))),
        Progress::Interrupted => Err(Failure::Quiet(Exit::Interrupted)),
        Progress::Cancelled | Progress::Continue => {
            ctx.err.line(Line::new().dim(m.add_cancelled()));
            Ok(None)
        }
    }
}

/// The form with what it needs at each key, for the terminal.
struct Questions<'a> {
    form: &'a mut Form,
    knowledge: &'a mut dyn Knowledge,
    m: &'a Messages,
}

impl Screen for Questions<'_> {
    fn press(&mut self, key: Key) -> Progress {
        self.form.press(key, self.m, self.knowledge)
    }

    fn lines(&mut self, done: bool) -> (Vec<Line>, Option<(usize, usize)>) {
        self.form.lines(self.m, self.knowledge, done)
    }
}

/// Every folder of the store and its parents, each ending with `/`: what
/// `tab` can complete.
fn folders(store: &Store) -> Vec<String> {
    let mut folders = Vec::new();
    for folder in store.folders().unwrap_or_default() {
        let mut prefix = String::new();
        for part in folder.split('/') {
            prefix.push_str(part);
            prefix.push('/');
            folders.push(prefix.clone());
        }
    }
    folders
}

/// Why `path` cannot be the name of a new entry, as a failure.
fn refuse_path(store: &Store, path: &str) -> Option<Failure> {
    // Asking who would read the entry also checks that the name is valid
    // and that the store says who to encrypt for.
    if let Err(error) = store.recipients(path) {
        return Some(error.into());
    }
    store.contains(path).then(|| {
        Failure::Core(chjave_core::Error::EntryExists {
            path: path.to_string(),
        })
    })
}

/// The answers the form needs, from the real store.
struct StoreKnowledge<'a> {
    m: &'a Messages,
    store: &'a Store,
    readers: Readers,
}

impl Knowledge for StoreKnowledge<'_> {
    fn refuse_path(&mut self, path: &str) -> Option<String> {
        use chjave_core::Error;
        match self.store.recipients(path) {
            Err(Error::InvalidName { .. }) => return Some(self.m.invalid_name(path)),
            Err(_) => return Some(self.m.no_recipients()),
            Ok(_) => {}
        }
        self.store.contains(path).then(|| self.m.entry_exists(path))
    }

    fn sharing(&mut self, path: &str) -> Option<String> {
        // Only once a folder is typed: "mindlet/" in "mindlet/sen".
        let (folder, _) = path.rsplit_once('/')?;
        let probe = format!("{folder}/x");
        let others = self.readers.others(self.store, &probe);
        (!others.is_empty()).then(|| self.m.folder_shared_with(folder, &others))
    }
}
