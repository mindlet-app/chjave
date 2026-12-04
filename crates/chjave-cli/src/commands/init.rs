//! `chjave init`: start from what is already on the machine.
//!
//! Three steps: the store, the key, the sync. When a `pass` store is
//! already there, Chjave uses it as it is and converts nothing. Without a
//! store, it creates one, or brings one from elsewhere (`--clone`).
//! Without a key, it offers to create one, or imports a backup
//! (`--import-key`).
//!
//! Two things are said once, here: everything depends on the private key,
//! and the names of the entries can be read in the repository.
//!
//! What the mockup shows and this command does not do yet, because the
//! core cannot: add a remote to a store, remember a setting. Where that
//! is the case, the exact `git` command is given.

use std::io::{self, BufRead, Write};
use std::path::Path;

use chjave_core::Error;
use chjave_core::git::{Repository, SyncStatus};
use chjave_core::gpg::{Gpg, Key, Protection};
use chjave_core::health;
use chjave_core::store::Store;

use super::DOT;
use super::doctor::shell_quote;
use super::status::top_folders;
use crate::cli::InitArgs;
use crate::context::{self, Ctx};
use crate::exit::{Exit, Failure, Outcome};
use crate::history::{remote_host, remote_label};
use crate::readers::{key_id, person_name};
use crate::style::{Line, Paint, Role};

pub fn run(ctx: &Ctx, args: &InitArgs) -> Outcome {
    let m = &ctx.m;
    let out = &ctx.out;
    let root = Store::default_root();
    let place = context::tilde(&root);

    out.line(Line::new().strong(m.init_welcome()));
    out.blank();

    // --- 1 · the store
    out.line(Line::more().strong(m.init_step_store()));
    if let Some(address) = &args.clone {
        bring_store(ctx, address, &root)?;
    }
    let existing = root.is_dir();
    if existing {
        let health = health::inspect(&root);
        out.line(Line::mark("✓").text(m.init_found(&place)).dim(format!(
            "{DOT}{}{DOT}{}",
            m.entries(health.entry_count),
            m.folders(top_folders(&root))
        )));
        out.line(Line::more().dim(m.init_used_as_is()));
    } else {
        out.line(Line::mark("·").text(m.init_no_store(&place)));
        out.line(Line::more().dim(m.init_will_create()));
        out.line(
            Line::more()
                .dim(m.init_have_one_elsewhere())
                .text("chjave init --clone <url>"),
        );
    }
    out.blank();

    // --- 2 · the key
    out.line(Line::more().strong(m.init_step_key()));
    if let Some(file) = &args.import_key {
        for key in Gpg::find()?.import_keys(file)? {
            out.line(key_line(m.init_key_imported(), &key));
        }
    }
    let recipients = health::inspect(&root).recipients;
    let key = if recipients.is_empty() {
        let key = choose_key(ctx, args)?;
        out.line(key_line(m.init_encrypt_for(), &key));
        Some(key)
    } else {
        let health = health::inspect(&root);
        match health.usable_keys.into_iter().next() {
            Some(key) => {
                out.line(key_line(m.init_encrypted_for(), &key));
                out.line(Line::mark("✓").text(m.init_key_is_here()));
                Some(key)
            }
            None => {
                out.line(
                    Line::fail()
                        .text(m.init_encrypted_for())
                        .strong(recipients.join(", ")),
                );
                out.line(Line::more().text(m.no_usable_key()));
                None
            }
        }
    };
    out.blank();

    // --- 3 · the sync
    out.line(Line::more().strong(m.init_step_sync()));
    let store = sync_step(ctx, args, &root, existing, key.as_ref())?;
    let status = store
        .repository()
        .and_then(|repository| repository.status())
        .unwrap_or_default();
    remote_lines(ctx, &root, &status);
    out.blank();

    // --- good to know
    let Some(key) = key else {
        // Nothing can be read without the key: not ready.
        return Err(Failure::Quiet(Exit::Key));
    };
    let count = store.entries().map_or(0, |entries| entries.len());
    out.line(Line::more().strong(m.init_good_to_know()));
    out.line(Line::warn().text(m.init_key_matters(count)));
    out.line(Line::more().dim(m.init_backup()).text(format!(
        "gpg --armor --export-secret-keys --output chjave-key.asc {}",
        key.fingerprint
    )));
    if status.is_repository {
        out.line(Line::mark("·").text(m.init_names_are_visible()));
    }
    out.blank();

    ctx.err.line(
        Line::ok()
            .strong(m.init_ready())
            .dim(m.init_try())
            .text("chjave"),
    );
    Ok(Exit::Ok)
}

/// `--clone`: copies a store from a Git address to where the store goes.
fn bring_store(ctx: &Ctx, address: &str, root: &Path) -> Result<(), Failure> {
    let m = &ctx.m;
    // Never on top of a store that is already there.
    let occupied = root
        .read_dir()
        .is_ok_and(|mut content| content.next().is_some());
    if occupied {
        return Err(Failure::message(m.init_clone_exists(&context::tilde(root))));
    }
    match Repository::clone_from(address, root) {
        Ok(_) => {
            ctx.out
                .line(Line::mark("✓").text(m.init_cloned(&remote_label(address))));
            Ok(())
        }
        // The usual explanation of "offline" talks about changes waiting
        // to be sent. Here there is no store yet: say only what is true.
        Err(Error::Offline) => {
            let host = remote_host(address).unwrap_or_else(|| remote_label(address));
            Err(Failure::Message {
                text: m.offline(&host),
                detail: Some(m.init_clone_nothing().to_string()),
                exit: Exit::Remote,
            })
        }
        Err(error) => Err(error.into()),
    }
}

/// "✓ The store is encrypted for A828 3691 723D CDD4 · Ada Example".
fn key_line(sentence: &str, key: &Key) -> Line {
    Line::mark("✓")
        .text(sentence)
        .strong(key_id(&key.fingerprint))
        .dim(format!("{DOT}{}", person_name(&key.user_id)))
}

/// Picks the key a new store will be encrypted for, among the keys whose
/// private half is on this machine.
fn choose_key(ctx: &Ctx, args: &InitArgs) -> Result<Key, Failure> {
    let m = &ctx.m;
    let gpg = Gpg::find()?;
    let mut keys = gpg.secret_keys().map_err(Failure::Core)?;

    if let Some(wanted) = &args.key {
        if !gpg.has_secret_key(wanted) {
            return Err(Error::KeyMissing {
                key: wanted.clone(),
            }
            .into());
        }
        // `gpg` accepts an email or a short id: keep the full fingerprint.
        let fingerprint = gpg
            .public_key(wanted)
            .map(|key| key.fingerprint)
            .unwrap_or_else(|| wanted.clone());
        return keys
            .into_iter()
            .find(|key| key.fingerprint == fingerprint)
            .ok_or_else(|| {
                Error::KeyMissing {
                    key: wanted.clone(),
                }
                .into()
            });
    }

    match keys.len() {
        0 => create_key(ctx, &gpg),
        1 => Ok(keys.remove(0)),
        _ if !ctx.can_ask() => Err(Failure::Usage(m.init_which_key())),
        count => {
            for (number, key) in keys.iter().enumerate() {
                ctx.out.line(
                    Line::more()
                        .strong(format!("{}  ", number + 1))
                        .text(key_id(&key.fingerprint))
                        .dim(format!("{DOT}{}", person_name(&key.user_id))),
                );
            }
            let choice = ask_number(ctx, m.init_ask_which_key(), count)?;
            Ok(keys.remove(choice - 1))
        }
    }
}

/// No key on this machine: offers to create one, or says how to get one.
fn create_key(ctx: &Ctx, gpg: &Gpg) -> Result<Key, Failure> {
    let m = &ctx.m;
    let out = &ctx.out;
    out.line(Line::mark("·").text(m.init_no_key()));
    if !ctx.can_ask() || !ask_yes(ctx, m.init_ask_create_key(), true)? {
        out.line(Line::more().text(m.init_make_a_key()));
        out.line(Line::more().text("  gpg --quick-generate-key \"Ada Example <ada@example.com>\""));
        out.line(Line::more().text(format!("  chjave init --import-key <{}>", m.word_file())));
        return Err(Failure::Quiet(Exit::Key));
    }
    let name = ask_text(ctx, m.init_ask_name())?;
    let email = ask_text(ctx, m.init_ask_email())?;
    // GnuPG opens its own window for the passphrase: say so before the
    // terminal seems to freeze.
    out.line(Line::more().dim(m.init_passphrase_notice()));
    let key = gpg.generate_key(&name, &email, Protection::Passphrase)?;
    out.line(key_line(m.init_key_created(), &key));
    Ok(key)
}

/// Makes sure the store exists, and settles whether it keeps a history
/// with Git.
fn sync_step(
    ctx: &Ctx,
    args: &InitArgs,
    root: &Path,
    existing: bool,
    key: Option<&Key>,
) -> Result<Store, Failure> {
    let m = &ctx.m;
    let has_repository = root.join(".git").exists();
    let has_recipients = !health::inspect(root).recipients.is_empty();

    if existing && has_recipients && has_repository {
        return Ok(Store::open(root)?);
    }

    // Something is missing: the store, its `.gpg-id`, or its repository.
    let git_available = Repository::at(root).is_ok();
    let with_git = if has_repository {
        true
    } else if args.no_git {
        false
    } else if !git_available {
        ctx.out.line(Line::warn().text(m.git_missing()));
        false
    } else if ctx.can_ask() {
        ask_yes(ctx, m.init_ask_git(), true)?
    } else {
        // Nobody to ask: a new store gets its history, as people who use
        // `pass git init` expect; an existing one is left as it is.
        !existing
    };

    let store = match key {
        Some(key) if !has_recipients => {
            let store = Store::create(root, std::slice::from_ref(&key.fingerprint), with_git)?;
            if !existing {
                ctx.out
                    .line(Line::mark("✓").text(m.init_created(&context::tilde(root))));
            }
            store
        }
        _ => Store::open(root)?,
    };

    if with_git && !has_repository {
        let repository = store.repository()?;
        repository.init()?;
        // An existing store: its entries enter the history now.
        repository.commit(&[root], "Add the existing entries")?;
        ctx.out.line(Line::mark("✓").text(m.init_git_started()));
    }
    Ok(store)
}

/// What the store is in step with, or how to give it a remote.
fn remote_lines(ctx: &Ctx, root: &Path, status: &SyncStatus) {
    let m = &ctx.m;
    let out = &ctx.out;
    let git = format!("git -C {}", shell_quote(root));
    let branch = status.branch.as_deref().unwrap_or("main");
    let push = format!("{git} push --set-upstream origin {branch}");

    if !status.is_repository {
        out.line(Line::mark("·").text(m.init_no_git()));
        return;
    }
    match &status.remote_url {
        Some(url) if status.upstream.is_some() => {
            out.line(Line::mark("✓").text(m.init_remote_found(&remote_label(url))));
            out.line(Line::more().dim(m.init_sync_is_automatic()));
        }
        Some(url) => {
            out.line(Line::warn().text(m.init_remote_not_linked(&remote_label(url))));
            out.line(Line::more().dim(m.init_to_link()).text(push));
        }
        None => {
            out.line(Line::mark("·").text(m.init_no_remote()));
            out.line(Line::more().dim(m.init_to_add_remote()));
            out.line(Line::more().text(format!("  {git} remote add origin <url>")));
            out.line(Line::more().text(format!("  {push}")));
        }
    }
}

/// Asks a yes-or-no question on the terminal. Enter alone takes the
/// default, shown in capital in "[Y/n]".
fn ask_yes(ctx: &Ctx, question: &str, default: bool) -> Result<bool, Failure> {
    let m = &ctx.m;
    let choices = m.yes_no_choices(default);
    loop {
        let answer = ask(ctx, question, &choices)?;
        let answer = answer.trim().to_lowercase();
        if answer.is_empty() {
            return Ok(default);
        }
        if let Some(yes) = m.read_yes_no(&answer) {
            return Ok(yes);
        }
    }
}

/// Asks for a number from 1 to `count`.
fn ask_number(ctx: &Ctx, question: &str, count: usize) -> Result<usize, Failure> {
    loop {
        let answer = ask(ctx, question, &format!("[1-{count}]"))?;
        if let Ok(number) = answer.trim().parse::<usize>()
            && (1..=count).contains(&number)
        {
            return Ok(number);
        }
    }
}

/// Asks for a line of text, until there is one.
fn ask_text(ctx: &Ctx, question: &str) -> Result<String, Failure> {
    loop {
        let answer = ask(ctx, question, "")?;
        let answer = answer.trim();
        if !answer.is_empty() {
            return Ok(answer.to_string());
        }
    }
}

/// Writes a question with its accent `?`, reads one line, then greys the
/// question: a question already answered no longer asks for attention.
fn ask(ctx: &Ctx, question: &str, choices: &str) -> Result<String, Failure> {
    let line = |live: bool| {
        let badge = if live { Role::Good } else { Role::Dim };
        Line::new()
            .push(badge, " ? ")
            .text(format!(" {question} "))
            .dim(if choices.is_empty() {
                String::new()
            } else {
                format!("{choices} ")
            })
    };
    ctx.err.prompt(line(true));

    let mut answer = String::new();
    let read = io::stdin().lock().read_line(&mut answer);
    if !matches!(read, Ok(count) if count > 0) {
        // The input was closed: there is nobody to answer.
        ctx.err.blank();
        return Err(Failure::Quiet(Exit::Error));
    }
    if ctx.err.paint() != Paint::Nothing {
        // Go up one line, erase it, and write it again, greyed.
        let _ = write!(io::stderr(), "\x1b[1A\r\x1b[2K");
        ctx.err.line(line(false).text(answer.trim()));
    }
    Ok(answer)
}
