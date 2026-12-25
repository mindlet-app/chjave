//! Secrets for developers: API keys, tokens, key files.
//!
//! They live in the store like any entry (`mindlet/dev/stripe-test`), with
//! two more lines that `pass` reads as notes: `env: STRIPE_SECRET_KEY` and
//! `expires: 2027-03-01`. A project says which ones it needs in a file kept
//! next to its code, `.env.chjave`, which holds no secret and can be
//! committed:
//!
//! ```text
//! # Stripe, test mode
//! STRIPE_SECRET_KEY=chjave://mindlet/dev/stripe-test
//! STRIPE_MODE=test
//! SENTRY_DSN=chjave://mindlet/dev/sentry#url
//! APPLE_API_KEY_PATH=chjave://mindlet/dev/apple-asc?file=AuthKey.p8
//! DATABASE_URL=postgres://app:${DB_PASSWORD}@${DB_HOST:-localhost}/app
//! ```
//!
//! A reference reads `chjave://PATH`, then optionally `?file` and `#PART`:
//! - `#PART` picks what to give: `password` (the first line, the default),
//!   `username`, `url`, `notes`, `otp` (the current code) or `all` (the
//!   whole text of the entry, as `pass show` prints it).
//! - `?file` writes the value into a private file and gives its path: what
//!   a key file needs. Its part is then `all` unless one is named, and
//!   `?file=AuthKey.p8` names the file.
//!
//! Any other value is passed as written, once its `${VAR}` are replaced
//! (see [`crate::expand`]). This module only reads and checks; `chjave run`
//! decrypts and starts the program.

use std::collections::HashSet;
use std::fmt;

use percent_encoding::percent_decode_str;
use zeroize::Zeroizing;

use crate::error::Result;
use crate::expand::{self, Letter, Template, TemplateProblem};
use crate::otp::Totp;
use crate::secret::Secret;

/// The start of a reference to an entry.
pub const SCHEME: &str = "chjave://";

/// The name of the file a project keeps its references in.
pub const ENV_FILE: &str = ".env.chjave";

/// How many days before its expiry a secret is said to expire soon.
pub const SOON_DAYS: i64 = 30;

/// How many days before its expiry a secret is worth a reminder.
pub const REMIND_DAYS: i64 = 7;

// ------------------------------------------------------------------ dates

/// A day of the calendar, without time or zone: what `expires:` holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Day {
    year: i32,
    month: u32,
    day: u32,
}

impl Day {
    /// Reads `2027-03-01`. Nothing else: a date written another way is
    /// shown as is, and never counted wrong.
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.trim().splitn(3, '-');
        let (year, month, day) = (parts.next()?, parts.next()?, parts.next()?);
        if year.len() != 4 || month.len() != 2 || day.len() != 2 {
            return None;
        }
        let digits = |part: &str| part.bytes().all(|b| b.is_ascii_digit());
        if !(digits(year) && digits(month) && digits(day)) {
            return None;
        }
        let date = Day {
            year: year.parse().ok()?,
            month: month.parse().ok()?,
            day: day.parse().ok()?,
        };
        let valid = (1..=12).contains(&date.month)
            && (1..=days_in_month(date.year, date.month)).contains(&date.day);
        valid.then_some(date)
    }

    /// The day of a Unix time, in UTC.
    pub fn from_unix(seconds: u64) -> Self {
        Self::from_days((seconds / 86_400) as i64)
    }

    /// Days since 1970-01-01. Howard Hinnant's `days_from_civil`.
    pub fn days(self) -> i64 {
        let year = i64::from(self.year) - i64::from(self.month <= 2);
        let era = year.div_euclid(400);
        let year_of_era = year - era * 400;
        let month = i64::from(self.month);
        let day_of_year =
            (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + i64::from(self.day) - 1;
        let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
        era * 146_097 + day_of_era - 719_468
    }

    /// The opposite of [`Day::days`].
    fn from_days(days: i64) -> Self {
        let days = days + 719_468;
        let era = days.div_euclid(146_097);
        let day_of_era = days - era * 146_097;
        let year_of_era =
            (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let shifted = (5 * day_of_year + 2) / 153;
        let day = (day_of_year - (153 * shifted + 2) / 5 + 1) as u32;
        let month = if shifted < 10 {
            shifted + 3
        } else {
            shifted - 9
        } as u32;
        let year = (year_of_era + era * 400 + i64::from(month <= 2)) as i32;
        Day { year, month, day }
    }
}

impl fmt::Display for Day {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Where a secret stands with its expiry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Expiry {
    /// Past: it stopped working `days` days ago (0: today).
    Expired { days: i64 },
    /// Within [`SOON_DAYS`]: `days` left.
    Soon { days: i64 },
    /// Later than that.
    Later { days: i64 },
}

impl Expiry {
    /// The state of `expires` on `today`. `None` when the date cannot be
    /// read: it is then shown as written.
    pub fn of(expires: &str, today: Day) -> Option<Self> {
        let left = Day::parse(expires)?.days() - today.days();
        Some(match left {
            ..=0 => Expiry::Expired { days: -left },
            1..=SOON_DAYS => Expiry::Soon { days: left },
            _ => Expiry::Later { days: left },
        })
    }

    /// Days before it stops working, negative once past.
    pub fn days_left(self) -> i64 {
        match self {
            Expiry::Expired { days } => -days,
            Expiry::Soon { days } | Expiry::Later { days } => days,
        }
    }

    /// True when it needs looking at: expired, or soon.
    pub fn is_due(self) -> bool {
        !matches!(self, Expiry::Later { .. })
    }
}

/// Whether to remind someone, today, of a secret that expires on
/// `expires`, the last reminder being from `last`.
///
/// Once a day during its last week, up to the day itself. After that it is
/// too late to prevent anything: only one more, if the machine was off when
/// it expired, and none for what expired long ago.
pub fn reminds(expires: Day, last: Option<Day>, today: Day) -> bool {
    let left = expires.days() - today.days();
    if !(-SOON_DAYS..=REMIND_DAYS).contains(&left) {
        false
    } else if left >= 0 {
        last.is_none_or(|last| last < today)
    } else {
        last.is_none_or(|last| last < expires)
    }
}

// ------------------------------------------------------------- variables

/// True for a name a shell accepts: `STRIPE_SECRET_KEY`, `_private`.
pub fn is_variable_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// A variable name for an entry that has none, from its last part:
/// `STRIPE_TEST` for `mindlet/dev/stripe-test`.
pub fn variable_for(path: &str) -> String {
    let last = path.rsplit('/').next().unwrap_or(path);
    let mut name: String = last
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_uppercase()
            } else {
                '_'
            }
        })
        .collect();
    if name.starts_with(|c: char| c.is_ascii_digit()) || name.is_empty() {
        name.insert(0, '_');
    }
    name
}

/// `export NAME='value'`, quoted for any POSIX shell: what
/// `eval "$(chjave env)"` and direnv read.
pub fn export_line(name: &str, value: &str) -> String {
    format!("export {name}={}", in_quotes(value))
}

/// `word` as it is typed in a command: as it is when a shell reads nothing
/// in it, between quotes otherwise. A command shown to a person is copied,
/// and an entry may be named "l'équipe".
pub fn quote(word: &str) -> String {
    let is_plain = |c: char| c.is_alphanumeric() || "_-./:@%+,=".contains(c);
    // zsh looks for a program behind a first "=".
    if word.is_empty() || word.starts_with('=') || !word.chars().all(is_plain) {
        in_quotes(word)
    } else {
        word.to_string()
    }
}

/// `text` between single quotes, where a shell reads nothing but the end.
pub fn in_quotes(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

/// True when a shell that receives this variable would run what it holds.
///
/// `eval "$(chjave env)"` never runs a value, but a shell gives some names
/// a meaning: a command for each prompt, a file read by every script. The
/// prompts and the numbers of bash are expanded, `$(…)` included: those are
/// only refused when there is something to expand.
///
/// Programs have such variables too (`PATH`, `EDITOR`), and those are
/// useful: a `.env.chjave` is to be read like the code beside it.
pub fn is_run_by_shells(name: &str, value: &str) -> bool {
    match name {
        "PROMPT_COMMAND" | "BASH_ENV" | "ZDOTDIR" => true,
        // Often just `ENV=production`. For `sh`, the file to read first.
        "ENV" => value.contains(['$', '`', '/']),
        "PS0" | "PS1" | "PS2" | "PS3" | "PS4" | "PROMPT" | "PROMPT2" | "PROMPT3" | "PROMPT4"
        | "RPROMPT" | "RPROMPT2" | "RPS1" | "RPS2" | "SPROMPT" | "HISTCMD" | "LINENO"
        | "OPTIND" | "RANDOM" | "SECONDS" | "SRANDOM" => value.contains(['$', '`']),
        _ => false,
    }
}

// ------------------------------------------------------------ references

/// What a reference gives of an entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Password,
    Username,
    Url,
    Notes,
    /// The current two-factor code, never the secret behind it.
    Otp,
    /// The whole text, as written.
    All,
}

impl Part {
    pub fn name(self) -> &'static str {
        match self {
            Part::Password => "password",
            Part::Username => "username",
            Part::Url => "url",
            Part::Notes => "notes",
            Part::Otp => "otp",
            Part::All => "all",
        }
    }

    fn parse(name: &str) -> Option<Self> {
        [
            Part::Password,
            Part::Username,
            Part::Url,
            Part::Notes,
            Part::Otp,
            Part::All,
        ]
        .into_iter()
        .find(|part| part.name() == name)
    }
}

/// `chjave://mindlet/dev/stripe-test`, read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reference {
    pub path: String,
    pub part: Part,
    /// Given as a file rather than as a value; `Some(None)` lets the
    /// program name the file.
    pub file: Option<Option<String>>,
}

/// What is wrong with a reference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReferenceProblem {
    /// `chjave://` and nothing after it, or a name `pass` would refuse.
    BadPath,
    /// `#something` that is not a part.
    UnknownPart(String),
    /// `?something` that is not `file`.
    UnknownOption(String),
    /// `?file=a/b`: a file name, not a path.
    BadFileName(String),
}

impl Reference {
    /// Reads `text` if it is a reference: `None` when it does not start
    /// with `chjave://`.
    pub fn parse(text: &str) -> Option<std::result::Result<Self, ReferenceProblem>> {
        let rest = text.strip_prefix(SCHEME)?;
        Some(Self::parse_rest(rest))
    }

    /// The entry itself, as its first line: what `--with` gives.
    pub fn password_of(path: &str) -> Self {
        Reference {
            path: path.to_string(),
            part: Part::Password,
            file: None,
        }
    }

    fn parse_rest(rest: &str) -> std::result::Result<Self, ReferenceProblem> {
        let (rest, part) = match rest.split_once('#') {
            Some((rest, part)) => (
                rest,
                Some(
                    Part::parse(part)
                        .ok_or_else(|| ReferenceProblem::UnknownPart(part.to_string()))?,
                ),
            ),
            None => (rest, None),
        };
        let (path, file) = match rest.split_once('?') {
            None => (rest, None),
            Some((path, "file")) => (path, Some(None)),
            Some((path, option)) => match option.strip_prefix("file=") {
                Some(name) if is_file_name(name) => (path, Some(Some(name.to_string()))),
                Some(name) => return Err(ReferenceProblem::BadFileName(name.to_string())),
                None => return Err(ReferenceProblem::UnknownOption(option.to_string())),
            },
        };
        let path = percent_decode_str(path).decode_utf8_lossy();
        let path = path.trim_matches('/');
        let valid = !path.is_empty()
            && path
                .split('/')
                .all(|part| !part.is_empty() && part != "." && part != "..");
        if !valid {
            return Err(ReferenceProblem::BadPath);
        }
        // A file is a whole key file unless a part is named.
        let default = if file.is_some() {
            Part::All
        } else {
            Part::Password
        };
        Ok(Reference {
            path: path.to_string(),
            part: part.unwrap_or(default),
            file,
        })
    }

    /// The value this reference gives, from the decrypted `text` of its
    /// entry. `Ok(None)` when that part of the entry is empty.
    pub fn value(&self, text: &str, unix_seconds: u64) -> Result<Option<Zeroizing<String>>> {
        if self.part == Part::All {
            return Ok(Some(Zeroizing::new(text.to_string())));
        }
        let secret = Secret::parse(text);
        let filled = |value: &Option<String>| {
            value
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(|value| Zeroizing::new(value.to_string()))
        };
        Ok(match self.part {
            Part::Password => Some(Zeroizing::new(secret.password.clone()))
                .filter(|password| !password.is_empty()),
            Part::Username => filled(&secret.username),
            Part::Url => filled(&secret.url),
            Part::Notes => Some(Zeroizing::new(secret.notes.clone())).filter(|n| !n.is_empty()),
            Part::Otp => match secret.otp_uri.as_deref() {
                Some(uri) => Some(Zeroizing::new(
                    Totp::from_uri(uri)?.code_at(unix_seconds).code,
                )),
                None => None,
            },
            Part::All => unreachable!("handled above"),
        })
    }
}

fn is_file_name(name: &str) -> bool {
    !name.is_empty() && name != "." && name != ".." && !name.contains(['/', '\\', '\0'])
}

// --------------------------------------------------------- the env file

/// One line of a `.env.chjave` file: a variable and what it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Binding {
    pub name: String,
    pub value: Value,
    /// Its line in the file, counted from 1.
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    /// Written in the file, passed as is: `STRIPE_MODE=test`.
    Plain(String),
    /// Decrypted from the store when the program starts.
    Secret(Reference),
    /// Holds `${VAR}`: known once the lines above are.
    Template(Template),
}

/// What is wrong with a `.env.chjave` file, and on which line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvFileError {
    pub line: usize,
    pub problem: EnvFileProblem,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnvFileProblem {
    /// A line that is neither `NAME=value`, a comment nor empty.
    NoEquals,
    /// A name a shell would refuse.
    BadName(String),
    /// The same variable twice.
    Duplicate(String),
    /// A quote that is not closed on its line.
    Unclosed(String),
    BadReference {
        name: String,
        problem: ReferenceProblem,
    },
    /// A `${variable}` in the value of `name`.
    BadVariable {
        name: String,
        variable: String,
        problem: TemplateProblem,
    },
}

/// Reads a `.env.chjave` file: `NAME=value` per line, `#` comments, blank
/// lines, an optional `export ` before the name, and values in single or
/// double quotes as `.env` files write them. `${VAR}` is kept for later,
/// except between single quotes, where it is text.
pub fn parse_env_file(text: &str) -> std::result::Result<Vec<Binding>, EnvFileError> {
    let mut bindings = Vec::new();
    let mut seen = HashSet::new();
    for (index, raw) in text.lines().enumerate() {
        let line = index + 1;
        let fail = |problem| EnvFileError { line, problem };
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let trimmed = trimmed.strip_prefix("export ").unwrap_or(trimmed);
        let (name, value) = trimmed
            .split_once('=')
            .ok_or_else(|| fail(EnvFileProblem::NoEquals))?;
        let name = name.trim();
        if !is_variable_name(name) {
            return Err(fail(EnvFileProblem::BadName(name.to_string())));
        }
        if !seen.insert(name.to_string()) {
            return Err(fail(EnvFileProblem::Duplicate(name.to_string())));
        }
        let (written, letters) = unquote(value.trim())
            .ok_or_else(|| fail(EnvFileProblem::Unclosed(name.to_string())))?;
        let bad_reference = |problem| {
            fail(EnvFileProblem::BadReference {
                name: name.to_string(),
                problem,
            })
        };
        let bad_variable = |(variable, problem)| {
            fail(EnvFileProblem::BadVariable {
                name: name.to_string(),
                variable,
                problem,
            })
        };
        let value = match Template::parse(written, &letters).map_err(bad_variable)? {
            Some(template) => {
                if template.is_reference() {
                    let end = template.reference_end().map_err(|variable| {
                        bad_variable((variable, TemplateProblem::AfterEntryName))
                    })?;
                    // Any entry will do: only its end is checked here.
                    if let Some(Err(problem)) = Reference::parse(&format!("{SCHEME}x{end}")) {
                        return Err(bad_reference(problem));
                    }
                }
                Value::Template(template)
            }
            None => {
                let value: String = letters.iter().map(|letter| letter.char).collect();
                match Reference::parse(&value) {
                    Some(Ok(reference)) => Value::Secret(reference),
                    Some(Err(problem)) => return Err(bad_reference(problem)),
                    None => Value::Plain(value),
                }
            }
        };
        bindings.push(Binding {
            name: name.to_string(),
            value,
            line,
        });
    }
    Ok(bindings)
}

/// The value as `.env` files mean it: as written between its quotes, then
/// letter by letter, those written to be taken as is marked. `None` for a
/// quote left open.
fn unquote(value: &str) -> Option<(&str, Vec<Letter>)> {
    let literal = |char| Letter {
        char,
        is_literal: true,
    };
    let plain = |char| Letter {
        char,
        is_literal: false,
    };
    if let Some(rest) = value.strip_prefix('\'') {
        let written = &rest[..rest.find('\'')?];
        return Some((written, written.chars().map(literal).collect()));
    }
    if let Some(rest) = value.strip_prefix('"') {
        let mut letters = Vec::new();
        let mut chars = rest.char_indices();
        while let Some((at, c)) = chars.next() {
            letters.push(match c {
                '"' => return Some((&rest[..at], letters)),
                '\\' => literal(match chars.next()?.1 {
                    'n' => '\n',
                    't' => '\t',
                    other => other,
                }),
                other => plain(other),
            });
        }
        return None;
    }
    // Unquoted: a ` #` starts a comment.
    let end = value
        .char_indices()
        .find(|&(i, c)| c == '#' && value[..i].ends_with(char::is_whitespace))
        .map_or(value.len(), |(i, _)| i);
    let written = value[..end].trim_end();
    let mut letters: Vec<Letter> = written.chars().map(plain).collect();
    // A backslash is a letter here, as it always was, except in front of a
    // `${VAR}`: it says to leave it alone.
    let mut at = 0;
    while at < letters.len() {
        if letters[at].char == '\\' && expand::starts_variable(&letters[at + 1..]) {
            letters.remove(at);
            letters[at].is_literal = true;
        }
        at += 1;
    }
    Some((written, letters))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(text: &str) -> Day {
        Day::parse(text).unwrap()
    }

    #[test]
    fn reads_days_and_counts_them() {
        assert_eq!(day("1970-01-01").days(), 0);
        assert_eq!(day("2000-03-01").days(), 11_017);
        assert_eq!(Day::from_unix(0), day("1970-01-01"));
        assert_eq!(Day::from_unix(1_796_083_200), day("2026-12-01"));
        assert_eq!(day("2028-02-29").to_string(), "2028-02-29");
        for days in [-1000, 0, 11_017, 20_000, 60_000] {
            assert_eq!(Day::from_days(days).days(), days);
        }
        for wrong in [
            "2027-02-29",
            "2027-13-01",
            "27-03-01",
            "2027/03/01",
            "soon",
            "",
        ] {
            assert_eq!(Day::parse(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn says_when_a_secret_expires() {
        let today = day("2026-12-05");
        assert_eq!(
            Expiry::of("2026-12-01", today),
            Some(Expiry::Expired { days: 4 })
        );
        assert_eq!(
            Expiry::of("2026-12-05", today),
            Some(Expiry::Expired { days: 0 })
        );
        assert_eq!(
            Expiry::of("2027-01-04", today),
            Some(Expiry::Soon { days: 30 })
        );
        assert_eq!(
            Expiry::of("2027-03-01", today),
            Some(Expiry::Later { days: 86 })
        );
        assert_eq!(Expiry::of("next year", today), None);
    }

    #[test]
    fn reminds_once_a_day_during_the_last_week() {
        let expires = day("2026-12-24");
        let reminds = |today: &str, last: Option<&str>| reminds(expires, last.map(day), day(today));
        assert!(!reminds("2026-12-16", None));
        assert!(reminds("2026-12-17", None));
        assert!(!reminds("2026-12-17", Some("2026-12-17")));
        assert!(reminds("2026-12-18", Some("2026-12-17")));
        assert!(reminds("2026-12-24", Some("2026-12-23")));
        assert!(!reminds("2026-12-24", Some("2026-12-24")));
        // Expired: once if it went unsaid, never again.
        assert!(!reminds("2026-12-25", Some("2026-12-24")));
        assert!(reminds("2026-12-26", Some("2026-12-22")));
        assert!(!reminds("2026-12-27", Some("2026-12-26")));
        assert!(reminds("2026-12-26", None));
        assert!(!reminds("2027-02-01", None));
        // The reminders of an older date do not count for a new one.
        assert!(!super::reminds(
            day("2027-12-24"),
            Some(expires),
            day("2026-12-25")
        ));
        assert!(super::reminds(
            day("2027-12-24"),
            Some(expires),
            day("2027-12-20")
        ));
    }

    #[test]
    fn names_variables() {
        assert!(is_variable_name("STRIPE_SECRET_KEY") && is_variable_name("_x1"));
        assert!(!is_variable_name("1X") && !is_variable_name("A-B") && !is_variable_name(""));
        assert_eq!(variable_for("mindlet/dev/stripe-test"), "STRIPE_TEST");
        assert_eq!(variable_for("perso/1password.com"), "_1PASSWORD_COM");
    }

    #[test]
    fn quotes_for_the_shell() {
        assert_eq!(export_line("A", "it's"), r"export A='it'\''s'");
        assert_eq!(export_line("B", "$HOME `x`"), "export B='$HOME `x`'");
    }

    #[test]
    fn a_word_is_quoted_only_when_a_shell_would_read_something_in_it() {
        for plain in [
            "clients/aurore",
            "équipe",
            "v1.2_a-b",
            "git@github.com:aurore/x.git",
        ] {
            assert_eq!(quote(plain), plain);
        }
        assert_eq!(quote("l'équipe"), r"'l'\''équipe'");
        assert_eq!(quote("mon coffre"), "'mon coffre'");
        assert_eq!(quote(""), "''");
    }

    #[cfg(unix)]
    #[test]
    fn a_shell_reads_back_the_word_that_was_quoted() {
        for word in [
            "l'équipe d'ada",
            "a\"b\\c",
            "$HOME `id` $(id)",
            "*?[a]{b,c}",
            "#1; ls & x | y > z",
            "~ada",
            "=ls",
            "!x",
            "a\nb",
        ] {
            let output = std::process::Command::new("/bin/sh")
                .args(["-c", &format!("printf %s {}", quote(word))])
                .output()
                .unwrap();
            assert_eq!(String::from_utf8_lossy(&output.stdout), word);
        }
    }

    #[test]
    fn knows_what_a_shell_would_run() {
        assert!(is_run_by_shells("PROMPT_COMMAND", "ls"));
        assert!(is_run_by_shells("BASH_ENV", "./setup.sh"));
        assert!(is_run_by_shells("ENV", "./setup.sh"));
        assert!(is_run_by_shells("PS1", "$(ls) "));
        assert!(is_run_by_shells("OPTIND", "a[$(ls)]"));
        assert!(!is_run_by_shells("ENV", "production"));
        assert!(!is_run_by_shells("PROMPT", "You are a helpful assistant."));
        assert!(!is_run_by_shells("STRIPE_KEY", "$(ls) `ls`"));
    }

    #[test]
    fn reads_references() {
        let read = |text: &str| Reference::parse(text).unwrap();
        assert_eq!(
            read("chjave://mindlet/dev/stripe-test"),
            Ok(Reference::password_of("mindlet/dev/stripe-test"))
        );
        assert_eq!(read("chjave://a/b#url").unwrap().part, Part::Url);
        let file = read("chjave://a/apple?file=AuthKey.p8").unwrap();
        assert_eq!(
            (file.part, file.file),
            (Part::All, Some(Some("AuthKey.p8".into())))
        );
        let notes = read("chjave://a/apple?file#notes").unwrap();
        assert_eq!((notes.part, notes.file), (Part::Notes, Some(None)));
        assert_eq!(read("chjave://a%20b/c").unwrap().path, "a b/c");

        assert_eq!(read("chjave://"), Err(ReferenceProblem::BadPath));
        assert_eq!(read("chjave://a/../b"), Err(ReferenceProblem::BadPath));
        assert_eq!(
            read("chjave://a#pwd"),
            Err(ReferenceProblem::UnknownPart("pwd".into()))
        );
        assert_eq!(
            read("chjave://a?raw"),
            Err(ReferenceProblem::UnknownOption("raw".into()))
        );
        assert_eq!(
            read("chjave://a?file=../x"),
            Err(ReferenceProblem::BadFileName("../x".into()))
        );
        assert!(Reference::parse("https://example.com").is_none());
    }

    #[test]
    fn gives_each_part() {
        let text = "sk_123\nusername: ops\nenv: STRIPE_SECRET_KEY\n\
                    otpauth://totp/x?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ\nline\n";
        let value = |part| {
            let reference = Reference {
                part,
                ..Reference::password_of("x")
            };
            reference.value(text, 59).unwrap().map(|v| v.to_string())
        };
        assert_eq!(value(Part::Password).as_deref(), Some("sk_123"));
        assert_eq!(value(Part::Username).as_deref(), Some("ops"));
        assert_eq!(value(Part::Url), None);
        assert_eq!(value(Part::Notes).as_deref(), Some("line"));
        assert_eq!(value(Part::Otp).as_deref(), Some("287082"));
        assert_eq!(value(Part::All).as_deref(), Some(text));
    }

    #[test]
    fn reads_an_env_file() {
        let text = "# Stripe\n\
                    export STRIPE_SECRET_KEY=chjave://mindlet/dev/stripe-test\n\
                    \n\
                    MODE=test # the shop\n\
                    GREETING=\"say \\\"hi\\\"\"\n\
                    RAW='a#b'\n\
                    KEY_PATH=chjave://mindlet/dev/apple?file=AuthKey.p8\n";
        let bindings = parse_env_file(text).unwrap();
        let names: Vec<&str> = bindings.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(
            names,
            ["STRIPE_SECRET_KEY", "MODE", "GREETING", "RAW", "KEY_PATH"]
        );
        assert_eq!(
            bindings[0].value,
            Value::Secret(Reference::password_of("mindlet/dev/stripe-test"))
        );
        assert_eq!(bindings[1].value, Value::Plain("test".into()));
        assert_eq!(bindings[1].line, 4);
        assert_eq!(bindings[2].value, Value::Plain("say \"hi\"".into()));
        assert_eq!(bindings[3].value, Value::Plain("a#b".into()));
    }

    #[test]
    fn says_what_is_wrong_and_where() {
        let problem = |text: &str| parse_env_file(text).unwrap_err();
        assert_eq!(
            problem("A=1\nnonsense"),
            EnvFileError {
                line: 2,
                problem: EnvFileProblem::NoEquals
            }
        );
        assert_eq!(
            problem("MY-KEY=1").problem,
            EnvFileProblem::BadName("MY-KEY".into())
        );
        assert_eq!(
            problem("A=1\nA=2").problem,
            EnvFileProblem::Duplicate("A".into())
        );
        assert_eq!(
            problem("A=\"open").problem,
            EnvFileProblem::Unclosed("A".into())
        );
        assert_eq!(
            problem("A=chjave://x#nope").problem,
            EnvFileProblem::BadReference {
                name: "A".into(),
                problem: ReferenceProblem::UnknownPart("nope".into())
            }
        );
    }
}
