//! `chjave doctor`: what Chjave depends on, checked in order.
//!
//! What is fine stays grey and takes one line. Only what needs attention
//! gets a colour, and each problem comes with its repair. The most useful
//! line is the last one, where the eye stops: what to start with.
//!
//! The facts come from `health::inspect` in the core, which never asks for
//! a passphrase. Deciding what is fine and how to say it is done here.
//!
//! The mockup also checks the pinentry program, a backup of the private
//! key and clipboard managers. The core knows none of these yet, so they
//! are not shown: a check that always says "fine" would be a lie.

use std::env;
use std::path::Path;
use std::process::Command;

use chjave_core::git::SyncStatus;
use chjave_core::gpg::Gpg;
use chjave_core::health::{self, Health};
use chjave_core::store::Store;
use serde::Serialize;

use super::DOT;
use super::space::state::{self, Door, State};
use super::status::top_folders;
use crate::clipboard;
use crate::context::{self, Ctx};
use crate::exit::{Exit, Outcome};
use crate::history::remote_label;
use crate::messages::Messages;
use crate::readers::{key_id, person_name};
use crate::style::{Line, pad_right};

/// A key that expires within this many days deserves a look.
const EXPIRES_SOON_DAYS: u64 = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Level {
    Fine,
    /// Works, but the person should know.
    Look,
    /// Chjave cannot do its job until this is repaired.
    Repair,
}

/// The result of one check.
struct Check {
    /// A stable name for `--json`.
    id: &'static str,
    /// The space it is about, when it is one.
    folder: Option<String>,
    label: String,
    level: Level,
    /// One line. Greyed when fine, strong otherwise.
    summary: String,
    /// What it means, under the summary.
    explanation: Option<String>,
    /// The command that repairs it.
    fix: Option<String>,
}

impl Check {
    fn fine(id: &'static str, label: &str, summary: String) -> Self {
        Self {
            id,
            folder: None,
            label: label.to_string(),
            level: Level::Fine,
            summary,
            explanation: None,
            fix: None,
        }
    }

    fn problem(id: &'static str, label: &str, level: Level, summary: impl Into<String>) -> Self {
        Self {
            id,
            folder: None,
            label: label.to_string(),
            level,
            summary: summary.into(),
            explanation: None,
            fix: None,
        }
    }

    fn explained(mut self, explanation: impl Into<String>) -> Self {
        self.explanation = Some(explanation.into());
        self
    }

    fn about(mut self, folder: &str) -> Self {
        self.folder = Some(folder.to_string());
        self
    }

    fn fixed_by(mut self, command: impl Into<String>) -> Self {
        self.fix = Some(command.into());
        self
    }
}

#[derive(Serialize)]
struct DoctorJson<'a> {
    version: &'static str,
    checks: Vec<CheckJson<'a>>,
}

#[derive(Serialize)]
struct CheckJson<'a> {
    id: &'static str,
    /// The folder of a space, for the checks named "space".
    #[serde(skip_serializing_if = "Option::is_none")]
    folder: Option<&'a str>,
    /// "ok", "warning" or "error".
    status: &'static str,
    fix: Option<&'a str>,
}

pub fn run(ctx: &Ctx) -> Outcome {
    let m = &ctx.m;
    let root = Store::default_root();
    let health = health::inspect(&root);
    let checks = examine(ctx, &health);

    let count = |level| checks.iter().filter(|check| check.level == level).count();
    let (repair, look, fine) = (count(Level::Repair), count(Level::Look), count(Level::Fine));
    let exit = if repair > 0 { Exit::Error } else { Exit::Ok };

    if ctx.json {
        ctx.print_json(&DoctorJson {
            version: env!("CARGO_PKG_VERSION"),
            checks: checks
                .iter()
                .map(|check| CheckJson {
                    id: check.id,
                    folder: check.folder.as_deref(),
                    status: match check.level {
                        Level::Fine => "ok",
                        Level::Look => "warning",
                        Level::Repair => "error",
                    },
                    fix: check.fix.as_deref(),
                })
                .collect(),
        });
        return Ok(exit);
    }

    let out = &ctx.out;
    out.line(Line::new().dim(format!(
        "Chjave {}{DOT}{}{DOT}{}",
        env!("CARGO_PKG_VERSION"),
        system_name(),
        shell_name()
    )));
    out.blank();
    for check in &checks {
        for line in draw(m, check) {
            out.line(line);
        }
    }
    out.blank();

    if repair == 0 && look == 0 {
        out.line(Line::new().strong(m.doctor_all_fine()));
        return Ok(exit);
    }
    let mut parts = Vec::new();
    if repair > 0 {
        parts.push(m.doctor_to_repair(repair));
    }
    if look > 0 {
        parts.push(m.doctor_to_look_at(look));
    }
    if fine > 0 {
        parts.push(m.doctor_fine(fine));
    }
    out.line(Line::new().strong(parts.join(DOT)));

    // Repairs first, then what only deserves a look.
    let first_fix = [Level::Repair, Level::Look].into_iter().find_map(|level| {
        checks
            .iter()
            .find(|check| check.level == level && check.fix.is_some())
            .and_then(|check| check.fix.clone())
    });
    if let Some(fix) = first_fix {
        out.line(
            Line::new()
                .dim(m.doctor_start_with())
                .text(fix)
                .dim(m.doctor_then_again())
                .text("chjave doctor"),
        );
    }
    Ok(exit)
}

/// The lines of one check: a mark, its name, what was found.
fn draw(m: &Messages, check: &Check) -> Vec<Line> {
    let label = pad_right(&check.label, 17);
    let under = " ".repeat(21);
    let head = match check.level {
        Level::Fine => {
            return vec![Line::mark("✓").text(label).dim(check.summary.as_str())];
        }
        Level::Look => Line::warn(),
        Level::Repair => Line::fail(),
    };
    let mut lines = vec![head.text(label).strong(check.summary.as_str())];
    if let Some(explanation) = &check.explanation {
        lines.push(Line::new().text(format!("{under}{explanation}")));
    }
    if let Some(fix) = &check.fix {
        lines.push(
            Line::new()
                .text(under)
                .dim(m.doctor_repair())
                .text(fix.as_str()),
        );
    }
    lines
}

/// Runs the checks, in the order things depend on one another.
fn examine(ctx: &Ctx, health: &Health) -> Vec<Check> {
    let mut checks = vec![gpg(ctx, health)];
    // The key can only be judged when GnuPG is there and the store says
    // who it is encrypted for.
    if health.gpg_program.is_some() && health.store_exists && !health.recipients.is_empty() {
        checks.push(key(ctx, health));
    }
    checks.push(store(ctx, health));
    if health.store_exists {
        checks.push(remote(ctx, health));
        checks.extend(spaces(ctx, health));
    }
    checks.push(clipboard_check(ctx));
    checks
}

fn gpg(ctx: &Ctx, health: &Health) -> Check {
    let m = &ctx.m;
    match &health.gpg_program {
        Some(program) => {
            let version = health.gpg_version.as_deref().unwrap_or("?");
            Check::fine(
                "gpg",
                "gpg",
                format!("GnuPG {version}{DOT}{}", program.display()),
            )
        }
        None => {
            let check = Check::problem("gpg", "gpg", Level::Repair, m.gpg_missing())
                .explained(m.doctor_gpg_needed());
            if cfg!(target_os = "macos") {
                check.fixed_by("brew install gnupg")
            } else {
                check
            }
        }
    }
}

fn store(ctx: &Ctx, health: &Health) -> Check {
    let m = &ctx.m;
    let label = m.label_store();
    let place = context::tilde(&health.store_path);
    if !health.store_exists {
        return Check::problem("store", label, Level::Repair, m.store_missing(&place))
            .fixed_by("chjave init");
    }
    if health.recipients.is_empty() {
        return Check::problem("store", label, Level::Repair, m.no_recipients())
            .explained(m.no_recipients_why())
            .fixed_by("chjave init");
    }
    Check::fine(
        "store",
        label,
        format!(
            "{place}{DOT}{}{DOT}{}",
            m.entries(health.entry_count),
            m.folders(top_folders(&health.store_path))
        ),
    )
}

fn key(ctx: &Ctx, health: &Health) -> Check {
    let m = &ctx.m;
    let label = m.label_key();
    let Some(key) = health.usable_keys.first() else {
        return Check::problem("key", label, Level::Repair, m.no_usable_key())
            .explained(m.doctor_encrypted_for(&health.recipients.join(", ")));
    };
    let who = format!(
        "{}{DOT}{}",
        key_id(&key.fingerprint),
        person_name(&key.user_id)
    );
    let renew = format!("gpg --quick-set-expire {} 1y", key.fingerprint);
    let now = ctx.clock.now();
    match key.expires {
        None => Check::fine("key", label, format!("{who}{DOT}{}", m.key_never_expires())),
        Some(expires) if expires <= now => {
            let date = ctx.clock.full_date(m, expires);
            Check::problem("key", label, Level::Repair, m.key_expired(&date))
                .explained(who)
                .fixed_by(renew)
        }
        Some(expires) if expires - now < EXPIRES_SOON_DAYS * 86_400 => {
            let date = ctx.clock.full_date(m, expires);
            Check::problem("key", label, Level::Look, m.key_expires_soon(&date))
                .explained(who)
                .fixed_by(renew)
        }
        Some(expires) => {
            let date = ctx.clock.full_date(m, expires);
            Check::fine(
                "key",
                label,
                format!("{who}{DOT}{}", m.key_valid_until(&date)),
            )
        }
    }
}

fn remote(ctx: &Ctx, health: &Health) -> Check {
    let m = &ctx.m;
    let label = m.label_remote_long();
    let sync = &health.sync;
    let look = |summary: &str| Check::problem("remote", label, Level::Look, summary);

    if !health.git_found {
        let check = look(m.git_missing()).explained(m.doctor_git_needed());
        return if cfg!(target_os = "macos") {
            check.fixed_by("xcode-select --install")
        } else {
            check
        };
    }
    if !sync.is_repository {
        return look(m.not_a_repository())
            .explained(m.doctor_no_history())
            .fixed_by("chjave init");
    }
    let Some(url) = &sync.remote_url else {
        return look(m.no_remote())
            .explained(m.doctor_only_here())
            .fixed_by(format!(
                "git -C {} remote add origin <url>",
                shell_quote(&health.store_path)
            ));
    };
    exchanged(ctx, "remote", label, &health.store_path, sync, url)
}

/// How a repository stands against its remote.
fn exchanged(
    ctx: &Ctx,
    id: &'static str,
    label: &str,
    path: &Path,
    sync: &SyncStatus,
    url: &str,
) -> Check {
    let m = &ctx.m;
    if sync.upstream.is_none() {
        let branch = sync.branch.as_deref().unwrap_or("main");
        return Check::problem(id, label, Level::Look, m.doctor_never_sent()).fixed_by(format!(
            "git -C {} push --set-upstream origin {branch}",
            shell_quote(path)
        ));
    }
    if sync.ahead > 0 {
        let waiting = m.to_send_sentence(sync.ahead as usize);
        return Check::problem(id, label, Level::Look, waiting).fixed_by("chjave sync");
    }
    let mut summary = remote_label(url);
    if let Some(last) = sync.last_sync {
        let when = ctx.clock.moment(m, last);
        summary.push_str(&format!("{DOT}{}", m.last_sync(&when)));
    }
    Check::fine(id, label, summary)
}

/// One line per shared folder. The store itself has its own above.
fn spaces(ctx: &Ctx, health: &Health) -> Vec<Check> {
    let Ok(store) = Store::open(&health.store_path) else {
        return Vec::new();
    };
    let states = state::all(&store).unwrap_or_default();
    states
        .iter()
        .skip(1)
        .map(|state| space(ctx, &store, state).about(&state.folder))
        .collect()
}

/// The people first: somebody who waits is what the person can act on.
fn space(ctx: &Ctx, store: &Store, state: &State) -> Check {
    let m = &ctx.m;
    let folder = &state.folder;
    let quoted = shell_quote(Path::new(folder));
    let look = |summary: String| Check::problem("space", folder, Level::Look, summary);

    let door = Gpg::find()
        .and_then(|gpg| Door::of(store, &gpg, folder))
        .unwrap_or_default();
    if door.yours_waiting.is_some() {
        return look(m.space_waiting(folder)).fixed_by(format!("chjave space {quoted}"));
    }
    let accept = format!("chjave space accept {quoted}");
    if let Some(request) = door.requests.first() {
        let name = person_name(&request.key.user_id);
        return look(m.space_asks_to_read(name, folder)).fixed_by(accept);
    }
    if let Some(request) = door.to_check.first() {
        let name = person_name(&request.key.user_id);
        return look(m.space_key_to_check(name, folder)).fixed_by(accept);
    }
    let Some(url) = &state.sync.remote_url else {
        return look(m.space_has_no_repository(folder))
            .fixed_by(format!("chjave space share {quoted}"));
    };
    let path = store.root().join(folder);
    exchanged(ctx, "space", folder, &path, &state.sync, url)
}

fn clipboard_check(ctx: &Ctx) -> Check {
    let m = &ctx.m;
    let label = m.label_clipboard();
    if clipboard::is_supported() {
        Check::fine(
            "clipboard",
            label,
            m.doctor_clipboard_fine(clipboard::clear_delay()),
        )
    } else {
        Check::problem(
            "clipboard",
            label,
            Level::Repair,
            m.doctor_clipboard_missing(),
        )
        .explained(m.doctor_clipboard_without())
    }
}

/// "macOS 27.0", or the name of the system when it is not a Mac.
fn system_name() -> String {
    if cfg!(target_os = "macos") {
        let version = Command::new("/usr/bin/sw_vers")
            .arg("-productVersion")
            .output()
            .ok()
            .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_string())
            .filter(|version| !version.is_empty());
        match version {
            Some(version) => format!("macOS {version}"),
            None => "macOS".to_string(),
        }
    } else {
        env::consts::OS.to_string()
    }
}

/// "zsh", from `$SHELL`.
fn shell_name() -> String {
    env::var("SHELL")
        .ok()
        .and_then(|shell| {
            Path::new(&shell)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
        })
        .unwrap_or_else(|| "sh".to_string())
}

/// A path as it must be typed in a shell: quoted when it holds a space.
pub fn shell_quote(path: &Path) -> String {
    let text = context::tilde(path);
    if text.contains(' ') {
        // `~` is not expanded inside quotes: write the whole path.
        format!("'{}'", path.display())
    } else {
        text
    }
}
