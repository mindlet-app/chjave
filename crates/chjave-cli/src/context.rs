//! What every command needs: the language, where to write, what was asked.
//!
//! Data goes to the standard output, messages to the standard error
//! (clig.dev). So `chjave show x | pbcopy` passes the password alone, and
//! `chjave gen > file` still shows its grey line on screen.

use std::env;
use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use chjave_core::dev::quote;
use chjave_core::secret::Secret;
use chjave_core::store::Store;
use chjave_core::usage::{self, Usage};
use serde::Serialize;

use crate::dates::Clock;
use crate::exit::Failure;
use crate::messages::Messages;
use crate::style::{Line, Paint};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stream {
    Out,
    Err,
}

/// One of the two outputs, with what it can show.
#[derive(Debug, Clone, Copy)]
pub struct Printer {
    stream: Stream,
    terminal: bool,
    paint: Paint,
}

impl Printer {
    pub fn stdout(no_color: bool) -> Self {
        let terminal = io::stdout().is_terminal();
        Self {
            stream: Stream::Out,
            terminal,
            paint: Paint::detect(terminal, no_color),
        }
    }

    pub fn stderr(no_color: bool) -> Self {
        let terminal = io::stderr().is_terminal();
        Self {
            stream: Stream::Err,
            terminal,
            paint: Paint::detect(terminal, no_color),
        }
    }

    /// True when a person is looking at this output.
    pub fn is_terminal(&self) -> bool {
        self.terminal
    }

    pub fn paint(&self) -> Paint {
        self.paint
    }

    pub fn line(&self, line: Line) {
        self.raw(&self.paint.render(&line));
    }

    pub fn blank(&self) {
        self.raw("");
    }

    /// Writes `text` and a line break, as is.
    ///
    /// A failure to write is ignored on purpose: it means the reader went
    /// away (`chjave ls | head -1`), and there is nobody left to tell.
    pub fn raw(&self, text: &str) {
        let _ = match self.stream {
            Stream::Out => writeln!(io::stdout().lock(), "{text}"),
            Stream::Err => writeln!(io::stderr().lock(), "{text}"),
        };
    }

    /// Writes `text` without a line break and shows it at once: a question
    /// waiting for its answer.
    pub fn prompt(&self, line: Line) {
        let text = self.paint.render(&line);
        let _ = match self.stream {
            Stream::Out => {
                write!(io::stdout().lock(), "{text}").and_then(|()| io::stdout().flush())
            }
            Stream::Err => {
                write!(io::stderr().lock(), "{text}").and_then(|()| io::stderr().flush())
            }
        };
    }
}

pub struct Ctx {
    pub m: Messages,
    /// Where the data goes.
    pub out: Printer,
    /// Where the messages go.
    pub err: Printer,
    pub clock: Clock,
    /// `--json`: print data for a program, with stable English keys.
    pub json: bool,
    /// `--no-input`: never ask a question.
    pub no_input: bool,
    /// The command as it was typed, to say "run it again".
    pub typed: String,
}

impl Ctx {
    /// True when a person is there to answer a question.
    pub fn can_ask(&self) -> bool {
        !self.no_input && io::stdin().is_terminal() && self.err.is_terminal()
    }

    /// Opens the store `pass` uses.
    pub fn store(&self) -> Result<Store, Failure> {
        Ok(Store::open(Store::default_root())?)
    }

    /// Notes what was learned by decrypting `path`: whether it has a
    /// two-factor code, its variable and expiry and, when `used`, that it
    /// was just used. This is what sorts the selector, puts `2fa` in `ls`
    /// and lists the secrets for developers in the app.
    pub fn remember(&self, path: &str, secret: &Secret, used: bool) {
        change_usage(|usage| {
            usage.learn(path, secret);
            if used {
                usage.mark_used(path, now());
            }
        });
    }

    /// Prints `value` as JSON on the standard output.
    pub fn print_json<T: Serialize>(&self, value: &T) {
        match serde_json::to_string_pretty(value) {
            Ok(json) => self.out.raw(&json),
            Err(error) => self.err.raw(&error.to_string()),
        }
    }
}

/// The usage notes Chjave keeps outside the store.
pub fn load_usage() -> Usage {
    Usage::load(&usage_file())
}

/// Changes these notes. Losing one only costs the order of a list, so a
/// failure to save it never fails the command.
pub fn change_usage(change: impl FnOnce(&mut Usage)) {
    let _ = Usage::update(&usage_file(), change);
}

fn usage_file() -> PathBuf {
    usage::default_data_dir().join("usage.json")
}

/// Seconds since 1970, now.
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

/// A path as it is typed in a command. Between quotes, a shell does not
/// know `~`: the path is then whole.
pub fn quoted_path(path: &Path) -> String {
    let whole = path.display().to_string();
    let quoted = quote(&whole);
    if quoted == whole { tilde(path) } else { quoted }
}

/// `/Users/ada/.password-store` reads better as `~/.password-store`.
pub fn tilde(path: &Path) -> String {
    let home = env::var_os("HOME").map(PathBuf::from);
    match home.and_then(|home| path.strip_prefix(home).ok().map(Path::to_path_buf)) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_string(),
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}
