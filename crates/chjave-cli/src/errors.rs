//! Saying what went wrong, then what to do.
//!
//! The core names every failure. Here each one becomes a few lines for a
//! person: a sentence with the red `✗`, what happened, what to do. The
//! original message of `gpg` or `git` is quoted in grey for whoever wants
//! to search for it, never shown alone.
//!
//! Errors go to the standard error. A secret never appears in them: they
//! are built from entry names and from what the tools said, not from what
//! was decrypted.

use std::env;
use std::path::Path;

use chjave_core::Error;
use chjave_core::attachment::LIMIT;
use chjave_core::dev::quote;
use chjave_core::git::Repository;
use chjave_core::gpg::Gpg;
use chjave_core::share;
use chjave_core::store::Store;

use crate::context::{self, Ctx, quoted_path};
use crate::exit::Failure;
use crate::history::{remote_host, remote_label};
use crate::style::Line;
use crate::suggest;

/// Explains `failure` on the standard error. `verb` is the command that
/// was running ("show", "otp"…), to write suggestions as full commands.
pub fn report(ctx: &Ctx, verb: &str, failure: &Failure) {
    for line in explain(ctx, verb, failure) {
        ctx.err.line(line);
    }
}

pub fn explain(ctx: &Ctx, verb: &str, failure: &Failure) -> Vec<Line> {
    let m = &ctx.m;
    match failure {
        Failure::Quiet(_) => Vec::new(),
        Failure::Usage(text) => vec![
            Line::fail().strong(text.as_str()),
            Line::more().dim(m.usage_see_help()).text("chjave --help"),
        ],
        Failure::Message { text, detail, .. } => {
            let mut lines = vec![Line::fail().strong(text.as_str())];
            if let Some(detail) = detail {
                lines.push(Line::more().dim(detail.as_str()));
            }
            lines
        }
        Failure::NoOtp { path } => vec![
            Line::fail().strong(m.no_otp(path)),
            Line::more()
                .dim(m.to_give_it_one())
                .text(format!("chjave edit {}", quote(path))),
        ],
        Failure::Core(error) => core(ctx, verb, error, &Store::default_root()),
        Failure::InSpaces(failed) => {
            let root = Store::default_root().join(&failed.spaces[0]);
            let mut lines = core(ctx, verb, &failed.error, &root);
            let names: Vec<String> = failed
                .spaces
                .iter()
                .map(|space| match space.as_str() {
                    "" => m.space_personal().to_string(),
                    space => space.to_string(),
                })
                .collect();
            let which = Line::more().text(m.not_synced(&names, failed.is_partial));
            lines.insert(1, which);
            lines
        }
    }
}

/// `root` is the folder of the repository it is about.
fn core(ctx: &Ctx, verb: &str, error: &Error, root: &Path) -> Vec<Line> {
    let m = &ctx.m;
    fn title(text: impl Into<String>) -> Line {
        Line::fail().strong(text.into())
    }
    let said = |tool: &str, message: &str| Line::more().dim(m.tool_said(tool, message));
    let to_do = |hint: &str, command: &str| Line::more().dim(hint).text(command);

    match error {
        Error::EntryNotFound { path } => not_found(ctx, verb, path),
        Error::EntryExists { path } => vec![
            title(m.entry_exists(path)),
            to_do(m.to_see_it(), &format!("chjave show {}", quote(path))),
        ],
        Error::InvalidName { path } => vec![
            title(m.invalid_name(path)),
            Line::more().text(m.invalid_name_rule()),
        ],
        Error::StoreMissing { path } => vec![
            title(m.store_missing(&context::tilde(path))),
            to_do(m.to_create_one(), "chjave init"),
        ],
        Error::StoreUnreadable { path, source } => vec![
            title(m.store_unreadable(&context::tilde(path))),
            said(m.word_system(), &source.to_string()),
        ],
        Error::GpgMissing => {
            let mut lines = vec![title(m.gpg_missing())];
            if cfg!(target_os = "macos") {
                lines.push(to_do(m.to_install_it(), "brew install gnupg"));
            }
            lines
        }
        Error::KeyMissing { key } => {
            let mut lines = vec![title(m.key_missing(key)), Line::new()];
            lines.extend(section(m.what_happened(), [m.key_missing_why()]));
            lines.push(Line::new());
            lines.push(to_do(m.to_see_your_keys(), "chjave doctor"));
            lines
        }
        Error::KeyLocked { detail } => key_locked(ctx, detail),
        Error::NoRecipients => vec![
            title(m.no_recipients()),
            Line::more().text(m.no_recipients_why()),
            to_do(m.to_repair(), "chjave init"),
        ],
        Error::RecipientUnusable { key } => {
            if let Some((space, name)) = to_check(key) {
                return vec![
                    title(m.recipient_unusable(key)),
                    Line::more().text(m.space_key_unchecked(&space, &name)),
                    to_do(
                        m.to_check_it(),
                        &format!("chjave space accept {}", quote(&space)),
                    ),
                ];
            }
            vec![
                title(m.recipient_unusable(key)),
                Line::more().text(m.recipient_unusable_why()),
                to_do(m.share_see_the_readers(), "chjave share"),
                to_do(m.to_see_what_gpg_says(), &format!("gpg --list-keys {key}")),
            ]
        }
        Error::Gpg { message } => vec![title(m.gpg_failed()), said("gpg", message)],
        // The command line works with GnuPG and Git as programs: these come
        // from the in-process engines of the iPhone, and are only named here.
        Error::PublicKeyMissing { key } => vec![title(m.recipient_unusable(key))],
        Error::OpenPgp { message } => vec![title(m.gpg_failed()), said("OpenPGP", message)],
        Error::AccessDenied { detail } => vec![
            title(m.access_denied()),
            Line::more().text(m.access_denied_why()),
            said("git", detail),
        ],
        Error::HostKeyChanged { host } => vec![title(m.git_failed()), said("ssh", host)],
        Error::NoKeyFound => vec![title(m.no_key_found())],
        Error::LastOwnKey => vec![title(m.last_own_key())],
        // `NoOtp` normally arrives as `Failure::NoOtp`, with the entry.
        Error::NoOtp => vec![title(m.no_otp_here())],
        Error::InvalidOtp { reason } => vec![title(m.invalid_otp()), said(m.word_detail(), reason)],
        Error::GitMissing => {
            let mut lines = vec![title(m.git_missing())];
            if cfg!(target_os = "macos") {
                lines.push(to_do(m.to_install_it(), "xcode-select --install"));
            }
            lines
        }
        Error::NotARepository => vec![
            title(m.not_a_repository()),
            Line::more().text(m.nothing_to_sync()),
            to_do(m.to_make_it_one(), "chjave init"),
        ],
        Error::NoRemote => no_remote(ctx, root),
        Error::Offline => offline(ctx, root),
        Error::Conflict => conflict(ctx, root),
        Error::Git { message } => vec![title(m.git_failed()), said("git", message)],
        Error::SpaceOverlap { path } => vec![title(m.space_overlap(path))],
        Error::NotAStore => vec![title(m.not_a_store())],
        Error::RemoteNotEmpty => vec![title(m.remote_not_empty())],
        Error::Unsent => vec![
            title(m.unsent_changes()),
            to_do(m.to_send_them(), "chjave sync"),
        ],
        Error::GitHub { message } => vec![title(m.github_failed()), said("gh", message)],
        Error::AttachmentNotFound { name } => vec![title(m.file_not_found(name))],
        Error::AttachmentExists { name } => vec![
            title(m.file_exists(name)),
            Line::more().text(m.file_exists_options()),
        ],
        Error::InvalidAttachmentName { name } => vec![
            title(m.file_invalid_name(name)),
            Line::more().text(m.file_name_rule()),
            to_do(m.file_other_name(), "--name"),
        ],
        Error::AttachmentTooBig { size } => vec![
            title(m.file_too_big(&m.file_size(*size), &m.file_size(LIMIT))),
            Line::more().text(m.file_kept_for_ever()),
        ],
        Error::Io(source) => vec![
            title(m.unexpected()),
            said(m.word_system(), &source.to_string()),
        ],
    }
}

/// The space whose repository brought `key`, and the name on that key, when
/// it waits to be checked: whoever just joined reads, and cannot write yet.
fn to_check(key: &str) -> Option<(String, String)> {
    let store = Store::open(Store::default_root()).ok()?;
    let gpg = Gpg::find().ok()?;
    let key = key.to_ascii_uppercase();
    store.space_folders().ok()?.into_iter().find_map(|space| {
        let waiting = share::to_check(&store, &gpg, &space).ok()?;
        let found = waiting
            .into_iter()
            .find(|request| request.key.fingerprint.ends_with(&key))?;
        Some((space, found.key.name().to_string()))
    })
}

/// A heading in grey, then indented lines under it.
fn section<const N: usize>(heading: &str, lines: [String; N]) -> Vec<Line> {
    let mut section = vec![Line::more().dim(heading)];
    section.extend(
        lines
            .into_iter()
            .map(|line| Line::more().text(format!("  {line}"))),
    );
    section
}

/// Mockup 23: a typo must not cost a search.
fn not_found(ctx: &Ctx, verb: &str, path: &str) -> Vec<Line> {
    let m = &ctx.m;
    let mut lines = vec![Line::fail().strong(m.not_found(path))];
    let Ok(store) = Store::open(Store::default_root()) else {
        return lines;
    };
    let entries = store.entries().unwrap_or_default();

    let close = suggest::close_entries(&entries, path, 3);
    if !close.is_empty() {
        lines.push(Line::new());
        lines.push(Line::more().dim(m.did_you_mean()));
        for candidate in close {
            lines.push(Line::more().text(format!("  chjave {verb} {}", quote(&candidate))));
        }
    }

    // Point at the folder that was typed, when it exists.
    let folder = path.rsplit_once('/').map(|(folder, _)| folder);
    let prefix = folder.map(|folder| format!("{folder}/"));
    let folder_exists = prefix
        .as_ref()
        .is_some_and(|prefix| entries.iter().any(|entry| entry.path.starts_with(prefix)));
    let list = match folder {
        Some(folder) if folder_exists => format!("chjave ls {}", quote(folder)),
        _ => "chjave ls".to_string(),
    };
    lines.push(Line::new());
    lines.push(Line::more().dim(m.see_everything()).text(list));
    lines
}

// What the core writes in `KeyLocked { detail }`. These three sentences
// are the only way to tell the cases apart today; the core should give
// them as a type.
const CANCELLED: &str = "the passphrase prompt was cancelled";
const WRONG: &str = "the passphrase is wrong";

/// Mockup 24: the generic error that used to hide the real cause.
fn key_locked(ctx: &Ctx, detail: &str) -> Vec<Line> {
    let m = &ctx.m;
    match detail {
        CANCELLED => vec![
            Line::fail().strong(m.locked_cancelled()),
            Line::more().text(m.nothing_decrypted()),
        ],
        WRONG => vec![
            Line::fail().strong(m.locked_wrong()),
            Line::more().text(m.nothing_decrypted()),
        ],
        // "nothing could ask for the passphrase", and anything new.
        _ => {
            let over_ssh =
                env::var_os("SSH_CONNECTION").is_some() || env::var_os("SSH_TTY").is_some();
            let mut lines = vec![Line::fail().strong(m.locked_no_prompt()), Line::new()];
            lines.extend(section(
                m.what_happened(),
                [m.locked_no_prompt_why(over_ssh)],
            ));
            lines.push(Line::new());
            lines.extend(section(
                m.what_to_do(),
                ["export GPG_TTY=$(tty)".to_string(), ctx.typed.clone()],
            ));
            lines
        }
    }
}

fn no_remote(ctx: &Ctx, root: &Path) -> Vec<Line> {
    let m = &ctx.m;
    let git = format!("git -C {}", quoted_path(root));
    let branch = Repository::at(root)
        .and_then(|repository| repository.status())
        .ok()
        .and_then(|status| status.branch)
        .unwrap_or_else(|| "main".to_string());
    let mut lines = vec![Line::fail().strong(m.no_remote()), Line::new()];
    lines.extend(section(
        m.to_add_one(),
        [
            format!("{git} remote add origin <url>"),
            format!("{git} push --set-upstream origin {}", quote(&branch)),
        ],
    ));
    lines
}

/// Mockup 25: a calm failure. Nothing is lost, and the right answer is
/// often to do nothing.
fn offline(ctx: &Ctx, root: &Path) -> Vec<Line> {
    let m = &ctx.m;
    let repository = Repository::at(root).ok();
    let url = repository
        .as_ref()
        .and_then(|repository| repository.status().ok())
        .and_then(|status| status.remote_url)
        .unwrap_or_default();
    let host = remote_host(&url).unwrap_or_else(|| remote_label(&url));
    let pending = repository
        .and_then(|repository| repository.unsent().ok())
        .map_or(0, |commits| commits.len());

    let mut lines = vec![Line::fail().strong(m.offline(&host)), Line::new()];
    lines.extend(section(
        m.what_happened(),
        [m.offline_why(&host), m.offline_nothing_lost(pending)],
    ));
    lines.push(Line::new());
    lines.push(Line::more().dim(m.what_to_do()));
    lines.push(Line::more().text(format!("  {}", m.offline_do_nothing())));
    lines.push(
        Line::more()
            .text(format!("  {} ", m.offline_retry()))
            .strong("chjave sync"),
    );
    lines
}

fn conflict(ctx: &Ctx, root: &Path) -> Vec<Line> {
    let m = &ctx.m;
    let git = format!("git -C {}", quoted_path(root));
    let mut lines = vec![Line::fail().strong(m.conflict()), Line::new()];
    lines.extend(section(m.what_happened(), [m.conflict_why()]));
    lines.push(Line::new());
    lines.extend(section(
        m.what_to_do(),
        [m.conflict_by_hand(), format!("{git} pull --rebase")],
    ));
    lines
}
