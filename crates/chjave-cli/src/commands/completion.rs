//! `chjave completion`: the completion of the command line, for zsh, bash
//! and fish.
//!
//! The descriptions come from the definition of the commands, in the
//! language of the person: they never drift from what `chjave` accepts, and
//! they read like the rest of the help.
//!
//! For zsh the whole grammar is written in the script. bash and fish have
//! nothing to read one with: their scripts are a few lines that send the
//! line being typed, and `line.rs` says what comes next.
//!
//! What only the store knows (the entries, the folders) is asked while
//! completing, by `chjave __complete <kind> -- <word>`. That answer is made
//! of names and of the usage notes: nothing is decrypted, and it takes a
//! few milliseconds. GnuPG is only asked for the names of the people a
//! folder is shared with. The search is the one of the selector: `chjave
//! show gthb<TAB>` finds `mindlet/github`, the most used entries first.

mod bash;
mod fish;
mod line;

use std::fmt::Write as _;

use chjave_core::gpg::{Gpg, Key};
use chjave_core::search;
use chjave_core::store::{Entry, Store};
use chjave_core::usage::{Record, Usage};
use clap::{Arg, ArgAction};
use unicode_width::UnicodeWidthStr;

use self::line::Line;
use super::{DOT, log};
use crate::cli::{self, CompletionArgs, Field, Shell};
use crate::context::{self, Ctx};
use crate::dates::Clock;
use crate::exit::{Exit, Outcome};
use crate::messages::Messages;
use crate::style::{clean, is_hidden, pad_right};

/// The hidden command a shell runs to learn the entries and folders.
pub const ASK_COMMAND: &str = "__complete";

/// The longest name the descriptions line up after. Longer names push
/// their description further, rather than being cut.
const NAME_COLUMN: usize = 36;

pub fn run(ctx: &Ctx, args: &CompletionArgs, command: &mut clap::Command) -> Outcome {
    match args.shell {
        Shell::Zsh => {
            command.build();
            ctx.out.raw(&zsh(&ctx.m, command));
        }
        Shell::Bash => ctx.out.raw(bash::SCRIPT.trim_end()),
        Shell::Fish => ctx.out.raw(fish::SCRIPT.trim_end()),
    }
    Ok(Exit::Ok)
}

// ------------------------------------------------------------ candidates

/// What a shell can ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Every entry: `show`, and words typed after `chjave` alone.
    Entries,
    /// The entries that have, or may have, a 2FA code: `otp`.
    Otp,
    /// The folders, for `ls`.
    Folders,
    /// The folders with a repository of their own: `space leave`.
    Spaces,
    /// The folders, ending with `/`, where a new entry may go: `add`.
    Places,
    /// What `--with` takes: the dev secrets, and the folders.
    With,
    /// The entries, then the folders: what `mv` and `rm` take.
    All,
    /// The old versions of the entry already on the line: `restore --to`.
    Versions,
    /// Those who read the folder already on the line: `share --revoke`.
    People,
    /// The files of the entry already on the line: `file get`.
    Files,
}

impl Kind {
    fn parse(word: &str) -> Option<Self> {
        Some(match word {
            "entries" => Kind::Entries,
            "otp" => Kind::Otp,
            "folders" => Kind::Folders,
            "spaces" => Kind::Spaces,
            "places" => Kind::Places,
            "with" => Kind::With,
            "all" => Kind::All,
            "versions" => Kind::Versions,
            "people" => Kind::People,
            "files" => Kind::Files,
            _ => return None,
        })
    }

    fn name(self) -> &'static str {
        match self {
            Kind::Entries => "entries",
            Kind::Otp => "otp",
            Kind::Folders => "folders",
            Kind::Spaces => "spaces",
            Kind::Places => "places",
            Kind::With => "with",
            Kind::All => "all",
            Kind::Versions => "versions",
            Kind::People => "people",
            Kind::Files => "files",
        }
    }
}

/// One word the shell may write, and what to say beside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub value: String,
    pub about: String,
}

/// What the questions of a shell are answered from.
pub struct Sources<'a> {
    m: &'a Messages,
    clock: Clock,
    /// Without a store there is nothing to offer: a shell shows nothing
    /// rather than an error in the middle of a line.
    store: Option<Store>,
    usage: Usage,
}

impl<'a> Sources<'a> {
    fn new(m: &'a Messages) -> Self {
        Self {
            m,
            clock: Clock::system(),
            store: Store::open(Store::default_root()).ok(),
            usage: context::load_usage(),
        }
    }

    #[cfg(test)]
    fn without_store(m: &'a Messages) -> Self {
        Self {
            m,
            clock: Clock::system(),
            store: None,
            usage: Usage::load("/nonexistent"),
        }
    }

    /// The candidates for `word`. `line` is what the person already wrote:
    /// the versions depend on the entry.
    fn ask(&self, kind: Kind, word: &str, line: &Line) -> Vec<Candidate> {
        let Some(store) = &self.store else {
            return Vec::new();
        };
        match kind {
            Kind::Versions => line
                .positional("path")
                .map(|path| versions(self.m, &self.clock, store, path, word))
                .unwrap_or_default(),
            Kind::People => line
                .positional("folder")
                .map(|folder| people(self.m, store, folder, word))
                .unwrap_or_default(),
            Kind::Files => line
                .positional("path")
                .map(|path| files_of(self.m, store, path, word))
                .unwrap_or_default(),
            _ => candidates(self.m, &self.clock, store, &self.usage, kind, word),
        }
    }
}

/// Answers a shell. For zsh, `chjave __complete <kind> -- <word> [others]`:
/// the heading of the group on the first line, then one candidate per line,
/// the word and what to show for it, separated by a tab. `others` are the
/// other words of the line. For bash and fish, see their files.
pub fn answer(m: &Messages, arguments: &[String]) {
    let Some((asked, rest)) = arguments.split_first() else {
        return;
    };
    let sources = Sources::new(m);
    let mut root = cli::command(m, String::new());
    root.build();
    let text = match (asked.as_str(), Kind::parse(asked)) {
        ("bash", _) => bash::answer(&sources, &root, &bash::Typed::from_env(rest)),
        ("fish", _) => {
            let line = std::env::var("COMP_LINE").unwrap_or_default();
            fish::answer(&sources, &root, &line)
        }
        (_, Some(kind)) => {
            let rest = rest.strip_prefix(&["--".to_string()]).unwrap_or(rest);
            let word = rest.first().map(String::as_str).unwrap_or_default();
            let mut others: Vec<&str> = rest.iter().skip(1).map(String::as_str).collect();
            others.push("");
            let found = sources.ask(kind, word, &Line::read(&root, &others));
            render(m, kind, &found)
        }
        _ => return,
    };
    // A shell that stops reading early (`| head`) is not an error.
    let _ = std::io::Write::write_all(&mut std::io::stdout(), text.as_bytes());
}

/// The answer as the zsh script reads it.
fn render(m: &Messages, kind: Kind, found: &[Candidate]) -> String {
    let width = found
        .iter()
        .map(|candidate| candidate.value.width())
        .filter(|width| *width <= NAME_COLUMN)
        .max()
        .unwrap_or(0);
    let mut text = format!("{}\n", m.completion_group(kind.name()));
    for candidate in found {
        let shown = if candidate.about.is_empty() {
            candidate.value.clone()
        } else {
            format!(
                "{}  {}",
                pad_right(&candidate.value, width),
                candidate.about
            )
        };
        let _ = writeln!(text, "{}\t{}", one_line(&candidate.value), one_line(&shown));
    }
    text
}

/// A tab or a line break in a name would break an answer.
fn one_line(text: &str) -> String {
    text.replace(['\t', '\n'], " ")
}

/// The candidates for `word`, best first.
pub fn candidates(
    m: &Messages,
    clock: &Clock,
    store: &Store,
    usage: &Usage,
    kind: Kind,
    word: &str,
) -> Vec<Candidate> {
    match kind {
        Kind::Entries | Kind::Otp => {
            let mut entries = store.entries().unwrap_or_default();
            if kind == Kind::Otp {
                // An entry known to have no code is left out; one never opened may have one.
                entries.retain(|entry| {
                    record(usage, entry).and_then(|record| record.has_otp) != Some(false)
                });
            }
            let mut found: Vec<Entry> = ranked(usage, clock, entries, word);
            if kind == Kind::Otp {
                // Those known to have a code first, in the same order otherwise.
                found.sort_by_key(|entry| {
                    record(usage, entry).and_then(|record| record.has_otp) != Some(true)
                });
            }
            found
                .into_iter()
                .map(|entry| Candidate {
                    about: about_entry(m, clock, record(usage, &entry), kind),
                    value: entry.path,
                })
                .collect()
        }
        Kind::Folders | Kind::Places => folders(m, store, word, kind == Kind::Places),
        Kind::Spaces => {
            let spaces = store.space_folders().unwrap_or_default();
            let mut found = folders(m, store, word, false);
            found.retain(|folder| spaces.contains(&folder.value));
            found
        }
        Kind::All => {
            let mut found = candidates(m, clock, store, usage, Kind::Entries, word);
            // With its slash, a folder is never taken for an entry.
            found.extend(folders(m, store, word, true));
            found
        }
        Kind::With => {
            let entries = store.entries().unwrap_or_default();
            let dev: Vec<Entry> = entries
                .into_iter()
                .filter(|entry| record(usage, entry).is_some_and(|record| record.env.is_some()))
                .collect();
            let mut found: Vec<Candidate> = ranked(usage, clock, dev, word)
                .into_iter()
                .map(|entry| Candidate {
                    about: about_entry(m, clock, record(usage, &entry), kind),
                    value: entry.path,
                })
                .collect();
            found.extend(folders(m, store, word, false));
            found
        }
        // They need more than a word: see `Sources::ask`.
        Kind::Versions | Kind::People | Kind::Files => Vec::new(),
    }
}

/// The versions of an entry one can go back to, newest first: when, by
/// whom, and what changed. The current one is left out, unless the entry
/// was deleted.
fn versions(m: &Messages, clock: &Clock, store: &Store, path: &str, word: &str) -> Vec<Candidate> {
    let path = path.trim_matches('/');
    let versions = store.past(path).unwrap_or_default();
    let count = versions.len();
    versions
        .iter()
        .enumerate()
        .skip(usize::from(store.contains(path)))
        .map(|(index, version)| Candidate {
            value: format!("v{}", count - index),
            about: [
                clock.moment(m, version.commit.date),
                clean(&version.commit.author),
                log::describe(m, &version.change(), &version.commit.message),
            ]
            .join(DOT),
        })
        // `--to 3` means v3 too.
        .filter(|candidate| {
            candidate
                .value
                .trim_start_matches('v')
                .starts_with(word.trim_start_matches('v'))
        })
        .collect()
}

/// Those who read a folder, you left out, by their address: it has no
/// space and is meant for one person. Their key when it is not so.
fn people(m: &Messages, store: &Store, folder: &str, word: &str) -> Vec<Candidate> {
    let Ok(gpg) = Gpg::find() else {
        return Vec::new();
    };
    let folder = folder.trim_matches('/');
    let (_, recipients) = store.folder_recipients(folder).unwrap_or_default();
    let mine = gpg.secret_keys().unwrap_or_default();
    let keys: Vec<_> = recipients
        .into_iter()
        .map(|recipient| {
            let key = gpg.public_key(&recipient);
            (recipient, key)
        })
        .collect();
    let is_alone = |email: &str| {
        let same = |(_, key): &&(String, Option<Key>)| {
            key.as_ref()
                .is_some_and(|key| key.email().eq_ignore_ascii_case(email))
        };
        keys.iter().filter(same).count() == 1
    };
    let typed = word.to_lowercase();
    keys.iter()
        .filter(|(_, key)| {
            !key.as_ref()
                .is_some_and(|key| mine.iter().any(|own| own.fingerprint == key.fingerprint))
        })
        .map(|(recipient, key)| match key {
            Some(key) => {
                let email = key.email();
                let is_plain =
                    !email.is_empty() && !email.chars().any(|c| is_hidden(c) || c.is_whitespace());
                Candidate {
                    value: if is_plain && is_alone(email) {
                        email.to_string()
                    } else {
                        recipient.clone()
                    },
                    about: clean(key.name()),
                }
            }
            None => Candidate {
                value: recipient.clone(),
                about: m.share_unknown_key().to_string(),
            },
        })
        .filter(|person| {
            person.value.to_lowercase().starts_with(&typed)
                || person.about.to_lowercase().contains(&typed)
        })
        .collect()
}

/// The files kept with an entry: their names, and how big they are.
fn files_of(m: &Messages, store: &Store, path: &str, word: &str) -> Vec<Candidate> {
    let typed = word.to_lowercase();
    let files = store
        .attachments(path.trim_matches('/'))
        .unwrap_or_default();
    files
        .into_iter()
        .filter(|file| file.name.to_lowercase().starts_with(&typed))
        .map(|file| Candidate {
            about: m.file_size(file.size),
            value: file.name,
        })
        .collect()
}

fn record<'a>(usage: &'a Usage, entry: &Entry) -> Option<&'a Record> {
    usage.record(&entry.path)
}

/// The entries that match `word`, as the selector finds them: the most
/// used first when nothing is typed; the best match first otherwise, the
/// most used first among equal matches.
fn ranked(usage: &Usage, clock: &Clock, mut entries: Vec<Entry>, word: &str) -> Vec<Entry> {
    usage.sort(&mut entries, clock.now());
    if word.trim().is_empty() {
        return entries;
    }
    search::search(&entries, word)
        .into_iter()
        .map(|hit| hit.entry)
        .collect()
}

/// "STRIPE_SECRET_KEY · 2fa · used 3 h ago": what the usage notes know,
/// never a secret.
fn about_entry(m: &Messages, clock: &Clock, record: Option<&Record>, kind: Kind) -> String {
    let Some(record) = record else {
        return if kind == Kind::Otp {
            m.completion_unknown().to_string()
        } else {
            String::new()
        };
    };
    let mut parts = Vec::new();
    if let Some(env) = &record.env {
        parts.push(env.clone());
    }
    match record.has_otp {
        Some(true) => parts.push("2fa".to_string()),
        None if kind == Kind::Otp => parts.push(m.completion_unknown().to_string()),
        _ => {}
    }
    if let Some(expires) = &record.expires {
        parts.push(m.completion_expires(expires));
    }
    if record.last_used > 0 {
        parts.push(m.completion_used(&clock.ago(m, record.last_used)));
    }
    parts.join(" · ")
}

/// The folders that match `word`: those that start with it first, then
/// those that contain it. Each says how many entries it holds, and whether
/// other keys can read it.
fn folders(m: &Messages, store: &Store, word: &str, with_slash: bool) -> Vec<Candidate> {
    let entries = store.entries().unwrap_or_default();
    let typed = word.trim().trim_end_matches('/').to_lowercase();
    let mut found: Vec<(bool, String)> = store
        .folders()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|folder| {
            let lower = folder.to_lowercase();
            if typed.is_empty() || lower.starts_with(&typed) {
                Some((false, folder))
            } else if lower.contains(&typed) {
                Some((true, folder))
            } else {
                None
            }
        })
        .collect();
    found.sort();
    found
        .into_iter()
        .map(|(_, folder)| {
            let prefix = format!("{folder}/");
            let count = entries
                .iter()
                .filter(|entry| entry.path.starts_with(&prefix))
                .count();
            let mut about = m.entries(count);
            let keys = store
                .recipients(&format!("{prefix}x"))
                .map(|keys| keys.len())
                .unwrap_or(0);
            if keys > 1 {
                about.push_str(" · ");
                about.push_str(&m.completion_shared(keys));
            }
            Candidate {
                value: if with_slash { prefix } else { folder },
                about,
            }
        })
        .collect()
}

/// The fields `--field` takes, as they are called on screen.
fn field_names(m: &Messages) -> Vec<Candidate> {
    [
        (Field::Password, m.label_password()),
        (Field::Username, m.label_username()),
        (Field::Url, m.label_url()),
        (Field::Otp, m.label_otp()),
        (Field::Notes, m.label_notes()),
        (Field::Env, m.label_env()),
        (Field::Expires, m.label_expires()),
    ]
    .into_iter()
    .map(|(field, label)| Candidate {
        value: field.name().to_string(),
        about: label.to_string(),
    })
    .collect()
}

/// What `chjave help` takes: a command, or `codes`.
fn topics(m: &Messages, root: &clap::Command) -> Vec<Candidate> {
    let mut found = commands(root);
    found.retain(|command| command.value != "help");
    found.push(Candidate {
        value: "codes".to_string(),
        about: m.completion_exit_codes().to_string(),
    });
    found
}

/// The commands, each with the first sentence of its description.
fn commands(root: &clap::Command) -> Vec<Candidate> {
    root.get_subcommands()
        .map(|sub| Candidate {
            value: sub.get_name().to_string(),
            about: first_sentence(&sub.get_about().map(ToString::to_string).unwrap_or_default()),
        })
        .collect()
}

/// The name of a command inside another, `space share`: what `action` and
/// the messages know it by.
fn nested(outer: &str, command: &clap::Command) -> String {
    format!("{outer} {}", command.get_name())
        .trim_start()
        .to_string()
}

// ------------------------------------------------------------ zsh

/// The whole script: a completion function, `_chjave`, that works both
/// as a file in `$fpath` and evaluated from `~/.zshrc`.
fn zsh(m: &Messages, root: &clap::Command) -> String {
    let mut script = String::from(ZSH_HEAD);

    script.push_str("_chjave_commands() {\n  local -a commands=(\n");
    for command in commands(root) {
        let _ = writeln!(
            script,
            "    {}",
            quote(&format!("{}:{}", command.value, command.about))
        );
    }
    script.push_str("  )\n");
    let _ = writeln!(
        script,
        "  _describe -t commands {} commands && return 0",
        quote(m.completion_group("commands"))
    );
    script.push_str("  # Not a command: the words of chjave alone search the entries.\n");
    script.push_str("  _chjave_ask entries\n}\n\n");

    // The fields `show --field` prints alone; `help` takes a command, or
    // `codes`.
    for (name, words) in [("fields", field_names(m)), ("topics", topics(m, root))] {
        let _ = writeln!(script, "_chjave_{name}() {{\n  local -a {name}=(");
        for word in words {
            let _ = writeln!(
                script,
                "    {}",
                quote(&format!("{}:{}", word.value, word.about))
            );
        }
        let _ = write!(
            script,
            "  )\n  _describe -t {name} {} {name}\n}}\n\n",
            quote(m.completion_group(name))
        );
    }

    // The commands inside a command: `space share`.
    for sub in root.get_subcommands().filter(|sub| sub.has_subcommands()) {
        let name = sub.get_name();
        let _ = writeln!(
            script,
            "_chjave_{name}_commands() {{\n  local -a commands=("
        );
        for command in commands(sub) {
            let _ = writeln!(
                script,
                "    {}",
                quote(&format!("{}:{}", command.value, command.about))
            );
        }
        let _ = write!(
            script,
            "  )\n  _describe -t commands {} commands\n}}\n\n",
            quote(m.completion_group("commands"))
        );
    }

    // The command line itself.
    script.push_str("_chjave() {\n");
    script.push_str("  local curcontext=\"$curcontext\" state line ret=1\n");
    script.push_str("  typeset -A opt_args\n");
    script.push_str("  _arguments -C -s -S \\\n");
    for arg in root
        .get_arguments()
        .filter(|arg| !arg.is_positional() && !arg.is_hide_set())
    {
        for spec in option_specs(m, root, "", arg) {
            let _ = writeln!(script, "    {} \\", quote(&spec));
        }
    }
    script.push_str("    '1: :->command' \\\n    '*:: :->arguments' && ret=0\n\n");
    script.push_str("  case $state in\n");
    script.push_str("    command) _chjave_commands && ret=0 ;;\n");
    script.push_str("    arguments)\n");
    script.push_str("      curcontext=\"${curcontext%:*:*}:chjave-$words[1]:\"\n");
    script.push_str("      case $words[1] in\n");
    for sub in root.get_subcommands() {
        zsh_command(&mut script, m, "", sub, 8);
    }
    script.push_str("        (*) _chjave_ask entries && ret=0 ;;\n");
    script.push_str("      esac ;;\n  esac\n  return ret\n}\n\n");
    script.push_str(ZSH_TAIL);
    script
}

/// The case of one command, and of those inside it.
fn zsh_command(
    script: &mut String,
    m: &Messages,
    outer: &str,
    command: &clap::Command,
    indent: usize,
) {
    let name = nested(outer, command);
    let has_more = command.has_subcommands();
    let pad = " ".repeat(indent);
    let _ = writeln!(script, "{pad}({})", command.get_name());
    let how = if has_more { "-C -s -S" } else { "-s -S" };
    let _ = writeln!(script, "{pad}  _arguments {how} \\");
    for arg in command.get_arguments().filter(|arg| !arg.is_hide_set()) {
        let specs = if arg.is_positional() {
            positional_spec(m, &name, arg).into_iter().collect()
        } else {
            option_specs(m, command, &name, arg)
        };
        for spec in specs {
            let _ = writeln!(script, "{pad}    {} \\", quote(&spec));
        }
    }
    if !has_more {
        let _ = writeln!(script, "{pad}    && ret=0 ;;");
        return;
    }
    let _ = write!(
        script,
        "{pad}    '1: :->inner' \\\n{pad}    '*:: :->rest' && ret=0\n\
         {pad}  case $state in\n\
         {pad}    inner) _chjave_{name}_commands && ret=0 ;;\n\
         {pad}    rest)\n\
         {pad}      curcontext=\"${{curcontext%:*:*}}:chjave-{name}-$words[1]:\"\n\
         {pad}      case $words[1] in\n"
    );
    for inner in command.get_subcommands() {
        zsh_command(script, m, &name, inner, indent + 8);
    }
    let _ = writeln!(script, "{pad}      esac ;;\n{pad}  esac ;;");
}

/// The part of the script that does not depend on the commands: asking
/// `chjave` for the entries and offering them.
const ZSH_HEAD: &str = r#"#compdef chjave
# The completion of chjave, written by `chjave completion zsh`.
# Entries and folders are asked to chjave while completing: their names
# only, nothing is decrypted.

# The entries come the most used first, the commands and options in the
# order of the help: zsh and fzf-tab keep that order, unless told otherwise.
[[ -n $(zstyle -L ':completion:*:chjave*' sort) ]] ||
  zstyle ':completion:*:chjave(|-*):*' sort false

# Offers what `chjave __complete <kind>` answers. Its first line is the
# heading of the group; each line after it is a value, a tab, and how to
# show it. A value that does not start with what was typed was found by
# its letters, as the selector finds it: zsh is told not to filter it out,
# and the menu opens on the best one.
_chjave_ask() {
  local kind=$1 word=$PREFIX$SUFFIX heading line value fuzzy=0
  local -a lines values shown expl others
  # An option is being typed: the options are offered, not the entries.
  [[ $word == -* ]] && return 1
  # zsh runs it with LANG=C: it is told the person's own language.
  local -a locale=(LANG=${(q)LANG})
  [[ -n $LC_MESSAGES ]] && locale+=(LC_MESSAGES=${(q)LC_MESSAGES})
  [[ -n $LC_ALL ]] && locale+=(LC_ALL=${(q)LC_ALL})
  # The versions of which entry, the people of which folder.
  [[ $kind == (versions|people|files) ]] &&
    others=("${(@Q)words[1,CURRENT-1]}" "${(@Q)words[CURRENT+1,-1]}")
  lines=("${(@f)$(_call_program chjave-$kind $locale chjave __complete $kind -- ${(q)word} ${(q)others} 2>/dev/null)}")
  heading=${lines[1]}
  for line in "${(@)lines[2,-1]}"; do
    [[ -n $line ]] || continue
    values+=("${line%%$'\t'*}")
    shown+=("${line#*$'\t'}")
  done
  (( $#values )) || return 1
  _description -V chjave-$kind expl "$heading"
  if [[ $kind == places ]]; then
    # A folder for a new entry: its name follows the slash, without a space.
    compadd "$expl[@]" -l -d shown -S '' -a values
    return
  fi
  for value in "${values[@]}"; do
    [[ $value == ${word}* ]] || { fuzzy=1; break }
  done
  if (( fuzzy )); then
    compstate[insert]=menu
    compadd "$expl[@]" -l -d shown -U -a values
  else
    compadd "$expl[@]" -l -d shown -a values
  fi
}

# `file add` takes a file of this machine, the others one of the entry.
_chjave_kept_file() {
  if [[ ${${(@)words[2,-1]:#-*}[1]} == add ]]; then
    _files
  else
    _chjave_ask files
  fi
}

"#;

const ZSH_TAIL: &str = r#"if [[ $zsh_eval_context[-1] == loadautofunc ]]; then
  # Loaded from $fpath, on the first TAB.
  _chjave "$@"
else
  # Evaluated from ~/.zshrc, after compinit.
  compdef _chjave chjave
fi
"#;

/// The `_arguments` lines of an option: one per name, each excluding the
/// option itself (unless it can be repeated) and those it conflicts with.
fn option_specs(m: &Messages, command: &clap::Command, name: &str, arg: &Arg) -> Vec<String> {
    let names = names_of(arg);
    if names.is_empty() {
        return Vec::new();
    }
    let repeated = matches!(arg.get_action(), ArgAction::Append | ArgAction::Count);
    let mut excluded: Vec<String> = excluded_by(command, arg)
        .into_iter()
        .flat_map(names_of)
        .collect();
    let mut seen = std::collections::HashSet::new();
    excluded.retain(|name| seen.insert(name.clone()));
    let help = escape_brackets(&arg.get_help().map(ToString::to_string).unwrap_or_default());
    let takes_value = arg.get_action().takes_values();
    let optional = arg
        .get_num_args()
        .is_some_and(|range| range.min_values() == 0);
    let value = takes_value.then(|| {
        let label = arg
            .get_value_names()
            .and_then(|names| names.first().map(ToString::to_string))
            .unwrap_or_default();
        let action = zsh_action(m, action(name, arg.get_id().as_str()));
        let separator = if optional { "::" } else { ":" };
        format!("{separator}{label}:{action}")
    });
    names
        .iter()
        .map(|option| {
            let mut spec = String::new();
            if repeated {
                spec.push('*');
            }
            if !excluded.is_empty() {
                let _ = write!(spec, "({})", excluded.join(" "));
            }
            spec.push_str(option);
            if takes_value {
                // `--length=8` or `--length 8`, as clap reads them, and so a
                // value that may be left out (`--pin`, `--pin 4`); `-n8`.
                spec.push(if option.starts_with("--") { '=' } else { '+' });
            }
            let _ = write!(spec, "[{help}]");
            if let Some(value) = &value {
                spec.push_str(value);
            }
            spec
        })
        .collect()
}

/// The options that make no sense once `arg` is there: itself, unless it
/// can be repeated, and those it conflicts with.
fn excluded_by<'a>(command: &'a clap::Command, arg: &'a Arg) -> Vec<&'a Arg> {
    let mut excluded = Vec::new();
    if !matches!(arg.get_action(), ArgAction::Append | ArgAction::Count) {
        excluded.push(arg);
    }
    let is_here = command
        .get_arguments()
        .any(|other| other.get_id() == arg.get_id());
    if is_here {
        // clap keeps a conflict on the side that declared it: both sides
        // are read, so that `--length` also puts `--pin` away.
        excluded.extend(command.get_arg_conflicts_with(arg));
        excluded.extend(command.get_arguments().filter(|other| {
            other.get_id() != arg.get_id()
                && command
                    .get_arg_conflicts_with(other)
                    .iter()
                    .any(|conflict| conflict.get_id() == arg.get_id())
        }));
    }
    excluded
}

/// The `_arguments` line of an argument without a dash.
fn positional_spec(m: &Messages, name: &str, arg: &Arg) -> Option<String> {
    let id = arg.get_id().as_str();
    if arg.is_trailing_var_arg_set() || (name == "run" && id == "command") {
        // `chjave run -- npm run dev`: the program completes as it would alone.
        return Some("*::command:_normal".to_string());
    }
    if (name, id) == ("browser", "browsers") {
        // As many as there are browsers.
        return Some(format!("*::BROWSER:{}", zsh_action(m, action(name, id))));
    }
    let index = arg.get_index()?;
    let label = arg
        .get_value_names()
        .and_then(|names| names.first().map(ToString::to_string))
        .unwrap_or_else(|| id.to_uppercase());
    let separator = if arg.is_required_set() { ":" } else { "::" };
    let action = zsh_action(m, action(name, id));
    Some(format!("{index}{separator}{label}:{action}"))
}

/// How the value of an argument completes, in every shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    Ask(Kind),
    Fields,
    Topics,
    /// One of these words, split by spaces.
    Words(&'static str),
    Files,
    /// A file of the entry already on the line; after `file add`, one of
    /// this machine.
    KeptFile,
    /// The address of a repository.
    Address,
    /// Nothing to offer, only what is expected: a number, a day.
    Say(&'static str),
}

fn action(command: &str, id: &str) -> Action {
    match (command, id) {
        ("show" | "edit" | "restore", "path") => Action::Ask(Kind::Entries),
        ("otp", "path") => Action::Ask(Kind::Otp),
        ("mv", "from") | ("rm" | "log", "path") => Action::Ask(Kind::All),
        ("mv", "to") | ("add", "path") => Action::Ask(Kind::Places),
        ("ls" | "share", "folder") => Action::Ask(Kind::Folders),
        ("restore", "to") => Action::Ask(Kind::Versions),
        ("share", "revoke") => Action::Ask(Kind::People),
        ("share", "with" | "export_key") => Action::Files,
        ("space share", "folder") => Action::Ask(Kind::Folders),
        ("space invite" | "space accept" | "space leave", "space") => Action::Ask(Kind::Spaces),
        ("space share", "with") | ("space invite", "login") => Action::Say("login"),
        ("space share", "url") | ("space join", "address") => Action::Address,
        // Never offered, though it is known: it is read aloud, or it proves
        // nothing.
        ("space accept", "fingerprint") => Action::Say("fingerprint"),
        ("show" | "restore", "field") => Action::Fields,
        ("help", "topic") => Action::Topics,
        ("completion", "shell") => Action::Words("zsh bash fish"),
        ("hook", "tool") => Action::Words("direnv"),
        ("file", "path") => Action::Ask(Kind::Entries),
        ("file", "file") => Action::KeptFile,
        ("file", "action") => Action::Words("ls add get rm"),
        ("file", "output") => Action::Files,
        ("browser", "action") => Action::Words("status install uninstall"),
        ("browser", "browsers") => Action::Words("chrome brave edge arc chromium"),
        ("init", "clone") => Action::Address,
        (_, "with") => Action::Ask(Kind::With),
        (_, "env_file" | "from_file" | "import_key") => Action::Files,
        (_, "length" | "pin" | "limit") => Action::Say("number"),
        (_, "expires") => Action::Say("date"),
        _ => Action::Say("text"),
    }
}

/// An action as `_arguments` reads it. A leading space tells it to run our
/// functions as written, without slipping its own options in front of
/// their first word.
fn zsh_action(m: &Messages, action: Action) -> String {
    match action {
        Action::Ask(kind) => format!(" _chjave_ask {}", kind.name()),
        Action::Fields => " _chjave_fields".to_string(),
        Action::Topics => " _chjave_topics".to_string(),
        Action::Words(words) => format!("({words})"),
        Action::Files => "_files".to_string(),
        Action::KeptFile => " _chjave_kept_file".to_string(),
        Action::Address => "_urls".to_string(),
        Action::Say(what) => format!(" _message -r {}", shell_word(m.completion_message(what))),
    }
}

/// `-c` and `--clip`, and the visible aliases: `--username` for `--user`.
fn names_of(arg: &Arg) -> Vec<String> {
    let mut names = Vec::new();
    if let Some(short) = arg.get_short() {
        names.push(format!("-{short}"));
    }
    if let Some(long) = arg.get_long() {
        names.push(format!("--{long}"));
    }
    for alias in arg.get_visible_aliases().unwrap_or_default() {
        names.push(format!("--{alias}"));
    }
    names
}

/// "Voir une entrée. Le mot de passe…" → "Voir une entrée".
fn first_sentence(text: &str) -> String {
    let text = text.trim();
    let end = text.find(". ").unwrap_or(text.len());
    text[..end].trim_end_matches('.').to_string()
}

/// Inside `[…]`, `_arguments` reads `]` and `\` as its own.
fn escape_brackets(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('[', "\\[")
        .replace(']', "\\]")
}

/// A word of the script, between single quotes.
fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// A word inside an action, itself inside single quotes: double quotes,
/// with what they would interpret escaped.
fn shell_word(text: &str) -> String {
    format!(
        "\"{}\"",
        text.replace(['"', '$', '`', '\\'], "").replace('\'', "’")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli;
    use crate::lang::Lang;
    use chjave_core::secret::Secret;
    use tempfile::TempDir;

    fn script(lang: Lang) -> String {
        let m = Messages::new(lang);
        let mut command = cli::command(&m, String::new());
        command.build();
        zsh(&m, &command)
    }

    #[test]
    fn every_command_is_offered_with_its_description() {
        let text = script(Lang::Fr);
        for name in [
            "show", "otp", "ls", "add", "edit", "gen", "mv", "rm", "log", "restore", "share",
            "space", "run", "env", "hook", "sync", "status", "init", "doctor", "browser", "mcp",
        ] {
            assert!(text.contains(&format!("    '{name}:")), "{name} missing");
        }
        assert!(text.contains("'show:Voir une entrée'"), "{text}");
        assert!(text.contains(
            "'otp:Donner le code 2FA d'\\''une entrée, et le temps qu'\\''il lui reste'"
        ));
    }

    #[test]
    fn options_know_their_values_and_conflicts() {
        let text = script(Lang::En);
        assert!(text.contains("'1:PATH: _chjave_ask entries'"), "{text}");
        assert!(text.contains("'1:PATH: _chjave_ask otp'"));
        assert!(text.contains("'1::FOLDER: _chjave_ask folders'"));
        assert!(text.contains("'1::PATH: _chjave_ask places'"));
        assert!(text.contains("--field=[") && text.contains(":NAME: _chjave_fields'"));
        // `--pin` takes the place of the recipe options, and the other way round.
        let pin = text.lines().find(|line| line.contains(")--pin=[")).unwrap();
        assert!(
            pin.contains("--length") && pin.contains("--no-symbols"),
            "{pin}"
        );
        let length = text
            .lines()
            .find(|line| line.contains(")--length=["))
            .unwrap();
        assert!(length.contains("--pin"), "{length}");
        // The order chjave gives is kept, by zsh and by fzf-tab.
        assert!(text.contains("zstyle ':completion:*:chjave(|-*):*' sort false"));
        // `--with` may be given several times.
        assert!(text.contains("'*--with=["), "{text}");
        assert!(text.contains("'*::command:_normal'"));
        assert!(text.contains(":VERSION: _chjave_ask versions'"));
        assert!(text.contains(":PERSON: _chjave_ask people'"));
        assert!(text.contains("'1:SHELL:(zsh bash fish)'"));
        assert!(text.contains("--username=["));
    }

    #[test]
    fn the_commands_of_space_have_their_own_arguments() {
        let text = script(Lang::En);
        for name in ["list", "share", "join", "invite", "accept", "leave"] {
            assert!(text.contains(&format!("    '{name}:")), "{name} missing");
            assert!(text.contains(&format!("({name})\n")), "{name} missing");
        }
        assert!(text.contains("'1: :->inner'"));
        assert!(text.contains("'1:SPACE: _chjave_ask spaces'"), "{text}");
        assert!(text.contains("the fingerprint they read to you"), "{text}");
    }

    #[test]
    fn the_script_is_valid_zsh() {
        let Ok(zsh) = which("zsh") else { return };
        let directory = TempDir::new().unwrap();
        let file = directory.path().join("_chjave");
        std::fs::write(&file, script(Lang::Fr)).unwrap();
        let status = std::process::Command::new(zsh)
            .arg("-n")
            .arg(&file)
            .status()
            .unwrap();
        assert!(status.success());
    }

    fn which(program: &str) -> Result<std::path::PathBuf, ()> {
        std::env::var_os("PATH")
            .and_then(|paths| {
                std::env::split_paths(&paths)
                    .map(|folder| folder.join(program))
                    .find(|path| path.is_file())
            })
            .ok_or(())
    }

    /// A store with a few entries, and the notes of a few uses.
    fn store() -> (TempDir, Store, Usage) {
        let directory = TempDir::new().unwrap();
        let root = directory.path().join("store");
        for path in [
            "mindlet/github",
            "mindlet/notion",
            "perso/github",
            "banque/qonto",
            "mindlet/dev/stripe",
        ] {
            let file = root.join(format!("{path}.gpg"));
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, b"").unwrap();
        }
        std::fs::write(root.join(".gpg-id"), "ME\n").unwrap();
        std::fs::write(root.join("mindlet/.gpg-id"), "ME\nCAMILLE\n").unwrap();
        let store = Store::open(&root).unwrap();
        let mut usage = Usage::load(directory.path().join("usage.json"));
        usage.mark_used("perso/github", 1_000_000);
        usage.set_has_otp("perso/github", true);
        usage.set_has_otp("banque/qonto", false);
        let mut stripe = Secret::default();
        stripe.env = Some("STRIPE_SECRET_KEY".to_string());
        usage.learn("mindlet/dev/stripe", &stripe);
        (directory, store, usage)
    }

    fn values(found: &[Candidate]) -> Vec<&str> {
        found
            .iter()
            .map(|candidate| candidate.value.as_str())
            .collect()
    }

    fn clock() -> Clock {
        Clock::stopped(1_000_000 + 3 * 3600, jiff::tz::TimeZone::UTC)
    }

    #[test]
    fn entries_are_found_by_their_letters_the_most_used_first() {
        let (_directory, store, usage) = store();
        let m = Messages::new(Lang::Fr);
        let found = candidates(&m, &clock(), &store, &usage, Kind::Entries, "gthb");
        assert_eq!(values(&found), ["perso/github", "mindlet/github"]);
        assert_eq!(found[0].about, "2fa · utilisée il y a 3 h");
        let all = candidates(&m, &clock(), &store, &usage, Kind::Entries, "");
        assert_eq!(all.len(), 5);
        assert_eq!(all[0].value, "perso/github");
    }

    #[test]
    fn otp_leaves_out_the_entries_known_to_have_no_code() {
        let (_directory, store, usage) = store();
        let m = Messages::new(Lang::Fr);
        let found = candidates(&m, &clock(), &store, &usage, Kind::Otp, "");
        assert_eq!(found[0].value, "perso/github");
        assert!(!values(&found).contains(&"banque/qonto"));
        assert!(
            found[1].about.contains("pas encore connu"),
            "{:?}",
            found[1]
        );
    }

    #[test]
    fn folders_say_their_size_and_who_shares_them() {
        let (_directory, store, usage) = store();
        let m = Messages::new(Lang::Fr);
        let found = candidates(&m, &clock(), &store, &usage, Kind::Places, "mi");
        assert_eq!(values(&found), ["mindlet/", "mindlet/dev/"]);
        assert_eq!(found[0].about, "3 entrées · partagé, 2 clés");
        let found = candidates(&m, &clock(), &store, &usage, Kind::Folders, "dev");
        assert_eq!(values(&found), ["mindlet/dev"]);
        // Once each, even with the entries of another folder in between.
        let found = candidates(&m, &clock(), &store, &usage, Kind::Folders, "");
        assert_eq!(
            values(&found),
            ["banque", "mindlet", "mindlet/dev", "perso"]
        );
    }

    #[test]
    fn with_offers_the_dev_secrets_then_the_folders() {
        let (_directory, store, usage) = store();
        let m = Messages::new(Lang::En);
        let found = candidates(&m, &clock(), &store, &usage, Kind::With, "");
        assert_eq!(found[0].value, "mindlet/dev/stripe");
        assert_eq!(found[0].about, "STRIPE_SECRET_KEY");
        assert!(values(&found).contains(&"mindlet/dev"));
    }

    #[test]
    fn the_answer_lines_up_and_never_breaks_a_line() {
        let m = Messages::new(Lang::En);
        let found = [
            Candidate {
                value: "a/b".to_string(),
                about: "2fa".to_string(),
            },
            Candidate {
                value: "long/name".to_string(),
                about: String::new(),
            },
        ];
        assert_eq!(
            render(&m, Kind::Entries, &found),
            "entries\na/b\ta/b        2fa\nlong/name\tlong/name\n"
        );
    }
}
