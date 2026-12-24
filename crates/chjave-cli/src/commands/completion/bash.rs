//! The completion for bash, from the 3.2 every Mac has to the latest.
//!
//! bash helps little: it has no place for a description, sees `@`, `=` and
//! `:` as the end of a word, and replaces what was typed by whatever the
//! candidates start with alike. All that is dealt with here, where it can
//! be tested, rather than in the script. The answer is the very words the
//! script hands to bash.

use std::env;

use unicode_width::UnicodeWidthStr;

use super::line::{Line, Offer, Word, files, from_program, split};
use super::{Candidate, Sources, one_line};
use crate::style::{cut, pad_right};

/// The line is sent in the environment, as bash does for `complete -C`:
/// arguments can be seen by the other users of the machine.
pub const SCRIPT: &str = r#"# The completion of chjave, written by `chjave completion bash`.
# What was typed is sent to chjave, which answers what can come next: names
# only, nothing is decrypted.

_chjave() {
  local answer line i=0
  COMPREPLY=()
  answer=$(
    # bash 3.2 does not say when a key puts the candidates in the line one
    # after the other: then they come without a description.
    if [[ -z ${COMP_TYPE:-} ]] && bind -q menu-complete >/dev/null 2>&1; then
      COMP_TYPE=37
    fi
    export COMP_LINE COMP_POINT COMP_TYPE COMP_WORDBREAKS COLUMNS
    command chjave __complete bash "${BASH_VERSINFO[0]}.${BASH_VERSINFO[1]}" 2>/dev/null
  )
  line=${answer%%$'\n'*}
  if [[ $line == program* ]] && _chjave_program "${line#program }"; then
    return
  fi
  [[ $answer == *$'\n'* ]] || return
  while IFS= read -r line; do
    COMPREPLY[i++]=$line
  done <<< "${answer#*$'\n'}"
}

# After `chjave run --`, a program completes as it would alone: what
# bash-completion knows of it, else the names of the commands. $1 is the
# line from the program on.
_chjave_program() {
  local rest=$COMP_LINE i=0 complete_from IFS=$' \t\n'
  if declare -F _comp_command_offset >/dev/null; then
    complete_from=_comp_command_offset
  elif declare -F _command_offset >/dev/null; then
    complete_from=_command_offset
  else
    # Its first word; the files are offered for the others.
    [[ $1 == *[[:space:]/]* ]] && return 1
    IFS=$'\n'
    COMPREPLY=($(compgen -c -- "$1"))
    [[ ${#COMPREPLY[@]} == 1 ]] && COMPREPLY[0]+=' '
    return 0
  fi
  # Which word of bash it is: they are not cut the same in every version.
  while (( ${#rest} > ${#1} && i < ${#COMP_WORDS[@]} )); do
    rest=${rest#"${COMP_WORDS[i]}"}
    rest=${rest#"${rest%%[![:space:]]*}"}
    i=$((i + 1))
  done
  compopt +o nospace 2>/dev/null
  "$complete_from" "$i"
  return 0
}

# chjave ends a word with a space itself: a folder has none, more follows.
# Before bash 4.4 the candidates are always sorted by name.
complete -o nosort -o nospace -F _chjave chjave 2>/dev/null ||
  complete -o nospace -F _chjave chjave
"#;

/// What bash says of the line being completed.
pub struct Typed {
    line: String,
    /// The cursor, in characters.
    point: usize,
    /// The characters bash ends a word at, besides the spaces.
    breaks: String,
    /// The key puts the candidates themselves in the line.
    is_menu: bool,
    columns: usize,
}

impl Typed {
    /// `arguments` holds the version of bash: "3.2".
    pub fn from_env(arguments: &[String]) -> Self {
        let read = |name: &str| env::var(name).unwrap_or_default();
        let line = read("COMP_LINE");
        let point: usize = read("COMP_POINT").parse().unwrap_or(usize::MAX);
        let counts_bytes = arguments.first().is_some_and(|version| {
            let mut numbers = version.split('.').map(|part| part.parse().unwrap_or(0));
            let version: (u32, u32) = (numbers.next().unwrap_or(0), numbers.next().unwrap_or(0));
            version < (4, 3)
        });
        Self {
            point: if counts_bytes {
                line.char_indices()
                    .take_while(|(at, _)| *at < point)
                    .count()
            } else {
                point
            },
            line,
            breaks: read("COMP_WORDBREAKS"),
            // `%` menu-complete, `*` insert-completions.
            is_menu: matches!(read("COMP_TYPE").as_str(), "37" | "42"),
            columns: read("COLUMNS").parse().unwrap_or(0),
        }
    }
}

/// The first line is `words`, or `program` and the line from there on; then
/// the words for bash.
pub fn answer(sources: &Sources, root: &clap::Command, typed: &Typed) -> String {
    let end = typed
        .line
        .char_indices()
        .nth(typed.point)
        .map_or(typed.line.len(), |(at, _)| at);
    let before = &typed.line[..end];
    let words = split(before);
    let words = from_program(&words);
    let values: Vec<&str> = words
        .iter()
        .skip(1)
        .map(|word| word.value.as_str())
        .collect();
    let Some(current) = words.last().filter(|_| !values.is_empty()) else {
        return String::new();
    };
    let (first, found) = match Line::read(root, &values).offer(sources, root, &current.value) {
        Offer::Words(found) => ("words".to_string(), found),
        Offer::Files => ("words".to_string(), files(&current.value)),
        Offer::Program(index) => {
            let start = words[index + 1].start;
            (
                format!("program {}", one_line(&typed.line[start..])),
                files(&current.value),
            )
        }
    };
    let mut text = first;
    for reply in replies(&found, current, before, typed) {
        text.push('\n');
        text.push_str(&reply);
    }
    text
}

/// The candidates as bash must get them.
fn replies(found: &[Candidate], current: &Word, before: &str, typed: &Typed) -> Vec<String> {
    let raw = &before[current.start..current.end];
    let kept = kept_by_bash(raw, current.quote, &typed.breaks);
    // What bash leaves alone, then what it replaces, without the quotes.
    let left = split(&raw[..kept])
        .pop()
        .map(|word| word.value)
        .unwrap_or_default();
    let replaced = current.value.strip_prefix(&left).unwrap_or_default();
    let is_home = raw.starts_with("~/");
    let found: Vec<(String, &Candidate)> = found
        .iter()
        .filter_map(|candidate| {
            // Found by its letters, but bash would keep the start of the
            // typed word in front of it.
            let value = candidate.value.strip_prefix(&left)?;
            Some((escape(&one_line(value), current.quote, is_home), candidate))
        })
        .collect();

    if let [(word, candidate)] = found.as_slice() {
        // bash closes the quote itself; a space would go inside.
        let is_over = !candidate.value.ends_with('/') && current.quote.is_none();
        return vec![format!("{word}{}", if is_over { " " } else { "" })];
    }
    let is_fuzzy = found.iter().any(|(_, candidate)| {
        !candidate
            .value
            .strip_prefix(&left)
            .is_some_and(|value| value.starts_with(replaced))
    });
    let is_told = !typed.is_menu
        && found
            .iter()
            .any(|(_, candidate)| !candidate.about.is_empty());
    let mut replies: Vec<String> = if is_told {
        described(&found, typed.columns)
    } else {
        found.into_iter().map(|(word, _)| word).collect()
    };
    if is_fuzzy && !typed.is_menu {
        // bash writes what all of them start with, in place of the typed
        // letters. With a blank one that is nothing: the letters stay.
        replies.push(" ".to_string());
    }
    replies
}

/// The words with what they are beside them, one per line. bash lists them
/// as they are, and only writes what they start with alike: never more
/// than the word.
fn described(found: &[(String, &Candidate)], columns: usize) -> Vec<String> {
    let widest = found
        .iter()
        .map(|(word, _)| word.width())
        .max()
        .unwrap_or(0);
    let width = widest.min(super::NAME_COLUMN);
    found
        .iter()
        .enumerate()
        .map(|(index, (word, candidate))| {
            let mut line = if candidate.about.is_empty() {
                word.clone()
            } else {
                format!("{}  {}", pad_right(word, width), one_line(&candidate.about))
            };
            if columns > 0 {
                // The word itself is never cut.
                line = cut(&line, columns.saturating_sub(2).max(word.width() + 1));
                if index == 0 {
                    // Wide enough that bash does not make two columns.
                    line = pad_right(&line, columns / 2);
                }
            }
            line
        })
        .collect()
}

/// How much of the typed word bash leaves alone: it replaces what follows
/// the open quote, else what follows the last character that ends a word
/// (`hello@example.org`, `--field=user`), as readline looks for it.
fn kept_by_bash(raw: &str, open: Option<char>, breaks: &str) -> usize {
    if let Some(open) = open {
        // The last one that is not closed.
        let mut quote = None;
        let mut start = 0;
        let mut characters = raw.char_indices();
        while let Some((at, c)) = characters.next() {
            match quote {
                Some(closing) if c == closing => quote = None,
                Some('\'') => {}
                _ if c == '\\' => {
                    characters.next();
                }
                None if c == '\'' || c == '"' => {
                    quote = Some(c);
                    start = at + 1;
                }
                _ => {}
            }
        }
        debug_assert_eq!(quote, Some(open));
        return start;
    }
    let mut kept = 0;
    let mut quote = None;
    let mut characters = raw.char_indices();
    while let Some((at, c)) = characters.next() {
        match quote {
            Some(closing) => {
                if c == closing {
                    quote = None;
                }
            }
            None if c == '\\' => {
                characters.next();
            }
            None if c == '\'' || c == '"' => quote = Some(c),
            None if breaks.contains(c) => kept = at + c.len_utf8(),
            None => {}
        }
    }
    kept
}

/// A name as it is typed in bash, or inside the quote that is open.
fn escape(text: &str, quote: Option<char>, is_home: bool) -> String {
    let mut escaped = String::new();
    let mut characters = text.chars().peekable();
    if is_home && text.starts_with("~/") {
        escaped.extend(characters.next());
    }
    for c in characters {
        match quote {
            Some('\'') if c == '\'' => escaped.push_str("'\\'"),
            Some('"') if matches!(c, '"' | '$' | '`' | '\\') => escaped.push('\\'),
            None if c.is_ascii() && !c.is_ascii_alphanumeric() && !"_-./,:@%+=".contains(c) => {
                escaped.push('\\');
            }
            _ => {}
        }
        escaped.push(c);
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;

    const BREAKS: &str = " \t\n\"'@><=;|&(:";

    fn replied(line: &str, found: &[(&str, &str)], columns: usize) -> Vec<String> {
        let found: Vec<Candidate> = found
            .iter()
            .map(|(value, about)| Candidate {
                value: value.to_string(),
                about: about.to_string(),
            })
            .collect();
        let typed = Typed {
            line: line.to_string(),
            point: line.chars().count(),
            breaks: BREAKS.to_string(),
            is_menu: false,
            columns,
        };
        let current = split(line).pop().unwrap();
        replies(&found, &current, line, &typed)
    }

    #[test]
    fn a_single_word_is_over_a_folder_is_not() {
        assert_eq!(
            replied("chjave show mi", &[("mindlet/github", "2fa")], 80),
            ["mindlet/github "]
        );
        assert_eq!(
            replied("chjave add mi", &[("mindlet/", "3")], 80),
            ["mindlet/"]
        );
        assert!(replied("chjave show zz", &[], 80).is_empty());
    }

    #[test]
    fn names_are_quoted_as_the_person_does() {
        let found = [("perso/l'été $1", "")];
        assert_eq!(replied("show pe", &found, 0), [r"perso/l\'été\ \$1 "]);
        assert_eq!(
            replied(r"show perso/l\'", &found, 0),
            [r"perso/l\'été\ \$1 "]
        );
        // Inside quotes: no space, bash closes them.
        assert_eq!(replied("show \"pe", &found, 0), [r"perso/l'été \$1"]);
        assert_eq!(replied("show 'pe", &found, 0), [r"perso/l'\''été $1"]);
        assert_eq!(
            replied("--with ~/De", &[("~/Desk top/", "")], 0),
            [r"~/Desk\ top/"]
        );
    }

    #[test]
    fn what_bash_keeps_of_the_word_is_not_said_again() {
        let found = [("mindlet/hello@example.org", "")];
        assert_eq!(
            replied("show mindlet/hello@ex", &found, 0),
            ["example.org "]
        );
        assert_eq!(
            replied("show mindlet/he", &found, 0),
            ["mindlet/hello@example.org "]
        );
        // Found by its letters: bash would write `hello@mindlet/…`.
        assert!(replied("show hello@ex", &found, 0).is_empty());
        assert_eq!(
            replied("show --field=us", &[("--field=username", "")], 0),
            ["username "]
        );
        // In quotes, or after a backslash, they end nothing.
        assert_eq!(
            replied("show \"mindlet/hello@ex", &found, 0),
            ["mindlet/hello@example.org"]
        );
        assert_eq!(
            replied(r"show mindlet/hello\@ex", &found, 0),
            ["mindlet/hello@example.org "]
        );
    }

    #[test]
    fn descriptions_line_up_one_per_line() {
        let found = [("a/b", "2fa · used 3 h ago"), ("a/long", "")];
        assert_eq!(
            replied("show a", &found, 60),
            [&pad_right("a/b     2fa · used 3 h ago", 30), "a/long"]
        );
        // Cut to the terminal, never the name.
        assert_eq!(replied("show a", &found, 16)[0], "a/b     2fa ·…");
        assert_eq!(replied("show a", &found, 4)[1], "a/long");
    }

    #[test]
    fn what_was_typed_stays_when_it_only_shares_letters() {
        let found = [("mindlet/github", ""), ("perso/github", "")];
        assert_eq!(
            replied("show gthb", &found, 0),
            ["mindlet/github", "perso/github", " "]
        );
        assert_eq!(replied("show ", &found, 0).len(), 2);
    }
}
