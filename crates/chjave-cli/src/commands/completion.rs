//! `chjave completion zsh`: the completion of the command line, for zsh.
//!
//! The script is written from the definition of the commands, in the
//! language of the person: it never drifts from what `chjave` accepts, and
//! the descriptions read like the rest of the help.
//!
//! What only the store knows (the entries, the folders) is asked while
//! completing, by `chjave __complete <kind> -- <word>`. That answer is made
//! of names and of the usage notes: nothing is decrypted, GnuPG is never
//! called, and it takes a few milliseconds. The search is the one of the
//! selector: `chjave show gthb<TAB>` finds `mindlet/github`, the most used
//! entries first.

use std::fmt::Write as _;

use chjave_core::search;
use chjave_core::store::{Entry, Store};
use chjave_core::usage::{Record, Usage};
use clap::{Arg, ArgAction};
use unicode_width::UnicodeWidthStr;

use crate::cli::{CompletionArgs, Field, Shell};
use crate::context::{self, Ctx};
use crate::dates::Clock;
use crate::exit::{Exit, Outcome};
use crate::messages::Messages;
use crate::style::pad_right;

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
    /// The folders, ending with `/`, where a new entry may go: `add`.
    Places,
    /// What `--with` takes: the dev secrets, and the folders.
    With,
    /// The entries, then the folders: what `mv` and `rm` take.
    All,
}

impl Kind {
    fn parse(word: &str) -> Option<Self> {
        Some(match word {
            "entries" => Kind::Entries,
            "otp" => Kind::Otp,
            "folders" => Kind::Folders,
            "places" => Kind::Places,
            "with" => Kind::With,
            "all" => Kind::All,
            _ => return None,
        })
    }

    fn name(self) -> &'static str {
        match self {
            Kind::Entries => "entries",
            Kind::Otp => "otp",
            Kind::Folders => "folders",
            Kind::Places => "places",
            Kind::With => "with",
            Kind::All => "all",
        }
    }
}

/// One word the shell may write, and what to say beside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub value: String,
    pub about: String,
}

/// Answers `chjave __complete <kind> [--] <word>`: the heading of the
/// group on the first line, then one candidate per line, the word and what
/// to show for it, separated by a tab. Without a store, nothing: a shell
/// shows nothing rather than an error in the middle of a line.
pub fn answer(m: &Messages, arguments: &[String]) {
    let mut words = arguments.iter().filter(|word| *word != "--");
    let Some(kind) = words.next().and_then(|word| Kind::parse(word)) else {
        return;
    };
    let word = words.next().map(String::as_str).unwrap_or_default();
    let Ok(store) = Store::open(Store::default_root()) else {
        return;
    };
    let usage = context::load_usage();
    let found = candidates(m, &Clock::system(), &store, &usage, kind, word);
    // A shell that stops reading early (`| head`) is not an error.
    let _ = std::io::Write::write_all(&mut std::io::stdout(), render(m, kind, &found).as_bytes());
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
        // A tab or a line break in a name would break the answer.
        let clean = |text: &str| text.replace(['\t', '\n'], " ");
        let _ = writeln!(text, "{}\t{}", clean(&candidate.value), clean(&shown));
    }
    text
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
    }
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

// ------------------------------------------------------------ zsh

/// The whole script: a completion function, `_chjave`, that works both
/// as a file in `$fpath` and evaluated from `~/.zshrc`.
fn zsh(m: &Messages, root: &clap::Command) -> String {
    let mut script = String::from(ZSH_HEAD);

    // The commands, each with the first sentence of its description.
    script.push_str("_chjave_commands() {\n  local -a commands=(\n");
    for sub in root.get_subcommands() {
        let about = sub.get_about().map(ToString::to_string).unwrap_or_default();
        let _ = writeln!(
            script,
            "    {}",
            quote(&format!("{}:{}", sub.get_name(), first_sentence(&about)))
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

    // The fields `show --field` prints alone.
    script.push_str("_chjave_fields() {\n  local -a fields=(\n");
    for field in [
        Field::Password,
        Field::Username,
        Field::Url,
        Field::Otp,
        Field::Notes,
        Field::Env,
        Field::Expires,
    ] {
        let label = match field {
            Field::Password => m.label_password(),
            Field::Username => m.label_username(),
            Field::Url => m.label_url(),
            Field::Otp => m.label_otp(),
            Field::Notes => m.label_notes(),
            Field::Env => m.label_env(),
            Field::Expires => m.label_expires(),
        };
        let _ = writeln!(
            script,
            "    {}",
            quote(&format!("{}:{label}", field.name()))
        );
    }
    let _ = write!(
        script,
        "  )\n  _describe -t fields {} fields\n}}\n\n",
        quote(m.completion_group("fields"))
    );

    // `help` takes a command, or `codes`.
    script.push_str("_chjave_topics() {\n  local -a topics=(\n");
    for sub in root
        .get_subcommands()
        .filter(|sub| sub.get_name() != "help")
    {
        let about = sub.get_about().map(ToString::to_string).unwrap_or_default();
        let _ = writeln!(
            script,
            "    {}",
            quote(&format!("{}:{}", sub.get_name(), first_sentence(&about)))
        );
    }
    let _ = writeln!(
        script,
        "    {}",
        quote(&format!("codes:{}", m.completion_exit_codes()))
    );
    let _ = write!(
        script,
        "  )\n  _describe -t topics {} topics\n}}\n\n",
        quote(m.completion_group("topics"))
    );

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
        let name = sub.get_name();
        let _ = writeln!(script, "        ({name})");
        script.push_str("          _arguments -s -S \\\n");
        for arg in sub.get_arguments().filter(|arg| !arg.is_hide_set()) {
            let specs = if arg.is_positional() {
                positional_spec(m, name, arg).into_iter().collect()
            } else {
                option_specs(m, sub, name, arg)
            };
            for spec in specs {
                let _ = writeln!(script, "            {} \\", quote(&spec));
            }
        }
        script.push_str("            && ret=0 ;;\n");
    }
    script.push_str("        (*) _chjave_ask entries && ret=0 ;;\n");
    script.push_str("      esac ;;\n  esac\n  return ret\n}\n\n");
    script.push_str(ZSH_TAIL);
    script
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
  local -a lines values shown expl
  # An option is being typed: the options are offered, not the entries.
  [[ $word == -* ]] && return 1
  # zsh runs it with LANG=C: it is told the person's own language.
  local -a locale=(LANG=${(q)LANG})
  [[ -n $LC_MESSAGES ]] && locale+=(LC_MESSAGES=${(q)LC_MESSAGES})
  [[ -n $LC_ALL ]] && locale+=(LC_ALL=${(q)LC_ALL})
  lines=("${(@f)$(_call_program chjave-$kind $locale chjave __complete $kind -- ${(q)word} 2>/dev/null)}")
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
    let mut excluded: Vec<String> = if repeated { Vec::new() } else { names.clone() };
    if command
        .get_arguments()
        .any(|other| other.get_id() == arg.get_id())
    {
        // clap keeps a conflict on the side that declared it: both sides
        // are read, so that `--length` also puts `--pin` away.
        for other in command.get_arg_conflicts_with(arg) {
            excluded.extend(names_of(other));
        }
        for other in command.get_arguments() {
            if other.get_id() != arg.get_id()
                && command
                    .get_arg_conflicts_with(other)
                    .iter()
                    .any(|conflict| conflict.get_id() == arg.get_id())
            {
                excluded.extend(names_of(other));
            }
        }
    }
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
        let action = action(m, name, arg.get_id().as_str());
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

/// The `_arguments` line of an argument without a dash.
fn positional_spec(m: &Messages, name: &str, arg: &Arg) -> Option<String> {
    let id = arg.get_id().as_str();
    if arg.is_trailing_var_arg_set() || (name == "run" && id == "command") {
        // `chjave run -- npm run dev`: the program completes as it would alone.
        return Some("*::command:_normal".to_string());
    }
    if (name, id) == ("browser", "browsers") {
        // As many as there are browsers.
        return Some(format!("*::BROWSER:{}", action(m, name, id)));
    }
    let index = arg.get_index()?;
    let label = arg
        .get_value_names()
        .and_then(|names| names.first().map(ToString::to_string))
        .unwrap_or_else(|| id.to_uppercase());
    let separator = if arg.is_required_set() { ":" } else { "::" };
    Some(format!("{index}{separator}{label}:{}", action(m, name, id)))
}

/// How the value of an argument completes. A leading space tells
/// `_arguments` to run our functions as written, without slipping its own
/// options in front of their first word.
fn action(m: &Messages, command: &str, id: &str) -> String {
    let say = |what: &str| format!(" _message -r {}", shell_word(m.completion_message(what)));
    match (command, id) {
        ("show" | "edit" | "restore", "path") => " _chjave_ask entries".to_string(),
        ("otp", "path") => " _chjave_ask otp".to_string(),
        ("mv", "from") | ("rm" | "log", "path") => " _chjave_ask all".to_string(),
        ("mv", "to") => " _chjave_ask places".to_string(),
        ("ls" | "share", "folder") => " _chjave_ask folders".to_string(),
        ("share", "with" | "export_key") => "_files".to_string(),
        ("add", "path") => " _chjave_ask places".to_string(),
        ("show" | "restore", "field") => " _chjave_fields".to_string(),
        ("help", "topic") => " _chjave_topics".to_string(),
        ("completion", "shell") => "(zsh)".to_string(),
        ("hook", "tool") => "(direnv)".to_string(),
        ("browser", "action") => "(status install uninstall)".to_string(),
        ("browser", "browsers") => "(chrome brave edge arc chromium)".to_string(),
        ("init", "clone") => "_urls".to_string(),
        (_, "with") => " _chjave_ask with".to_string(),
        (_, "env_file" | "from_file" | "import_key") => "_files".to_string(),
        (_, "length" | "pin" | "limit") => say("number"),
        (_, "expires") => say("date"),
        _ => say("text"),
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
            "show", "otp", "ls", "add", "gen", "run", "env", "hook", "sync", "status", "init",
            "doctor", "mcp",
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
        assert!(text.contains("--username=["));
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
        std::fs::write(root.join("mindlet/.gpg-id"), "ME\nANTHONY\n").unwrap();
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
