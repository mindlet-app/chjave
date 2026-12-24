//! What can come next on a command line: the part bash and fish share.
//!
//! zsh reads a line itself (`_arguments`). bash and fish do not, so
//! `chjave` does it for them, with the very definition it parses its
//! arguments with. They hand over the line as it was typed, quotes and
//! all: cut into words by the shell, it would come out different from one
//! version of bash to the next.

use std::path::Path;

use clap::Arg;

use super::{
    Action, Candidate, Kind, Sources, action, commands, excluded_by, field_names, names_of, nested,
    topics,
};

/// A word of the line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Word {
    /// Without its quotes and backslashes.
    pub value: String,
    /// Where it starts in the line, quotes included, and where it ends.
    pub start: usize,
    pub end: usize,
    /// The quote still open at the end of the word being typed.
    pub quote: Option<char>,
}

/// Cuts a line into words, as a shell does. The last one is the word being
/// typed: empty after a space.
pub fn split(line: &str) -> Vec<Word> {
    let mut words = Vec::new();
    let mut current: Option<Word> = None;
    let mut characters = line.char_indices();
    while let Some((at, c)) = characters.next() {
        let quote = current.as_ref().and_then(|word| word.quote);
        if quote.is_none() && c.is_whitespace() {
            words.extend(current.take());
            continue;
        }
        let word = current.get_or_insert(Word {
            value: String::new(),
            start: at,
            end: at,
            quote: None,
        });
        match (quote, c) {
            (Some(open), _) if c == open => word.quote = None,
            (None, '\'' | '"') => word.quote = Some(c),
            // Nothing is special between single quotes, not even this.
            (None | Some('"'), '\\') => match characters.next() {
                Some((_, next)) => {
                    // Between double quotes, only a few need it.
                    if quote.is_some() && !matches!(next, '"' | '\\' | '$' | '`') {
                        word.value.push('\\');
                    }
                    word.value.push(next);
                }
                // The line stops on a backslash: nothing to say about it.
                None => word.value.push('\\'),
            },
            _ => word.value.push(c),
        }
        word.end = characters.offset();
    }
    words.push(current.unwrap_or(Word {
        value: String::new(),
        start: line.len(),
        end: line.len(),
        quote: None,
    }));
    words
}

/// The words of `chjave` in a line that may start with others, as in
/// `sudo chjave show`.
pub fn from_program(words: &[Word]) -> &[Word] {
    let is_chjave = |word: &Word| Path::new(&word.value).file_name() == Some("chjave".as_ref());
    let start = words
        .iter()
        .position(is_chjave)
        // Under another name: an alias.
        .unwrap_or(0);
    &words[start..]
}

/// What the word being typed can be.
enum Next<'a> {
    /// A command, or a word that searches the entries.
    Command,
    /// More words that search the entries.
    Search,
    Option,
    /// The value of an argument.
    Value(&'a Arg),
    /// A word of the program of `run`, which starts at this one.
    Program(usize),
    Nothing,
}

/// A command line, read up to the word being typed.
pub struct Line<'a> {
    command: &'a clap::Command,
    /// The name of the command, `space share` for one inside another; empty
    /// for `chjave` itself.
    name: String,
    /// The options there already.
    used: Vec<&'a Arg>,
    /// The arguments without a dash, in order.
    positionals: Vec<String>,
    next: Next<'a>,
}

/// What a shell should offer.
#[derive(Debug, PartialEq, Eq)]
pub enum Offer {
    Words(Vec<Candidate>),
    /// Files, which each shell knows how to complete.
    Files,
    /// Whatever the program starting at this word completes with.
    Program(usize),
}

impl<'a> Line<'a> {
    /// Reads the words after `chjave`; the last one is being typed. `root`
    /// must be built.
    pub fn read(root: &'a clap::Command, words: &[&str]) -> Self {
        let mut line = Self {
            command: root,
            name: String::new(),
            used: Vec::new(),
            positionals: Vec::new(),
            next: Next::Nothing,
        };
        let Some((typed, before)) = words.split_last() else {
            return line;
        };
        // An option that waits for its value, and the end of the options.
        let mut waiting: Option<&Arg> = None;
        let mut is_over = false;
        for (index, word) in before.iter().enumerate() {
            if let Some(option) = waiting.take()
                && !(is_optional(option) && word.starts_with('-'))
            {
                continue;
            }
            if !is_over && *word == "--" {
                is_over = true;
            } else if !is_over && word.starts_with('-') && word.len() > 1 {
                waiting = line.option(word);
            } else if line.positionals.is_empty()
                && let Some(command) = line.command.find_subcommand(word)
            {
                line.command = command;
                line.name = nested(&line.name, command);
            } else if line.name == "run" {
                line.next = Next::Program(index);
                return line;
            } else {
                line.positionals.push(word.to_string());
            }
        }

        let is_option = !is_over && typed.starts_with('-');
        line.next = match waiting {
            Some(option) if !(is_option && is_optional(option)) => Next::Value(option),
            _ if is_option => match typed.split_once('=') {
                Some((name, _)) => line.find(name).map_or(Next::Nothing, Next::Value),
                None => Next::Option,
            },
            _ if line.command.has_subcommands() && line.positionals.is_empty() => Next::Command,
            _ if line.name.is_empty() => Next::Search,
            _ if line.name == "run" => Next::Program(before.len()),
            _ => line
                .command
                .get_positionals()
                .nth(line.positionals.len())
                .map_or(Next::Nothing, Next::Value),
        };
        line
    }

    /// The value of an argument without a dash, by its name.
    pub fn positional(&self, id: &str) -> Option<&str> {
        let index = self
            .command
            .get_positionals()
            .position(|arg| arg.get_id() == id)?;
        self.positionals.get(index).map(String::as_str)
    }

    fn find(&self, name: &str) -> Option<&'a Arg> {
        self.command
            .get_arguments()
            .find(|arg| names_of(arg).iter().any(|known| known == name))
    }

    /// Notes an option, `--clip`, `--length=8` or `-cy`. Gives it back when
    /// its value is the next word.
    fn option(&mut self, word: &str) -> Option<&'a Arg> {
        if word.starts_with("--") {
            let (name, value) = match word.split_once('=') {
                Some((name, value)) => (name, Some(value)),
                None => (word, None),
            };
            let arg = self.find(name)?;
            self.used.push(arg);
            return (value.is_none() && arg.get_action().takes_values()).then_some(arg);
        }
        let mut letters = word.chars().skip(1);
        while let Some(letter) = letters.next() {
            let arg = self.find(&format!("-{letter}"))?;
            self.used.push(arg);
            if arg.get_action().takes_values() {
                // `-n8`: the rest of the word is the value.
                return letters.next().is_none().then_some(arg);
            }
        }
        None
    }

    /// What to offer for `typed`, the last word.
    pub fn offer(&self, sources: &Sources, root: &clap::Command, typed: &str) -> Offer {
        let offer = |found: Vec<Candidate>| Offer::Words(found);
        match &self.next {
            Next::Nothing => offer(Vec::new()),
            Next::Program(index) => Offer::Program(*index),
            Next::Search => offer(sources.ask(Kind::Entries, typed, self)),
            Next::Command => {
                let commands = starting(commands(self.command), typed);
                offer(if commands.is_empty() && self.name.is_empty() {
                    // Not a command: the words of chjave alone search.
                    sources.ask(Kind::Entries, typed, self)
                } else {
                    commands
                })
            }
            Next::Option => offer(starting(self.options(typed), typed)),
            Next::Value(arg) => {
                // `--field=us`: the whole word is written again.
                let (before, value) = match typed.split_once('=') {
                    Some((name, value)) if typed.starts_with("--") && !arg.is_positional() => {
                        (format!("{name}="), value)
                    }
                    _ => (String::new(), typed),
                };
                let mut wanted = action(&self.name, arg.get_id().as_str());
                if wanted == Action::KeptFile {
                    wanted = match self.positional("action") {
                        Some("add") => Action::Files,
                        _ => Action::Ask(Kind::Files),
                    };
                }
                let mut found = match wanted {
                    Action::Files if before.is_empty() => return Offer::Files,
                    Action::Files => files(value),
                    Action::Ask(kind) => sources.ask(kind, value, self),
                    Action::Fields => starting(field_names(sources.m), value),
                    Action::Topics => starting(topics(sources.m, root), value),
                    Action::Words(words) => starting(fixed(words), value),
                    Action::KeptFile | Action::Address | Action::Say(_) => Vec::new(),
                };
                for candidate in &mut found {
                    candidate.value.insert_str(0, &before);
                }
                offer(found)
            }
        }
    }

    /// The options that still make sense, by their long name: the short one
    /// says nothing, and is only offered to the person who typed it.
    fn options(&self, typed: &str) -> Vec<Candidate> {
        let given = self.command.get_positionals().take(self.positionals.len());
        let gone: Vec<&Arg> = self
            .used
            .iter()
            .copied()
            .chain(given)
            .flat_map(|arg| excluded_by(self.command, arg))
            .collect();
        self.command
            .get_arguments()
            .filter(|arg| !arg.is_positional() && !arg.is_hide_set())
            .filter(|arg| !gone.iter().any(|gone| gone.get_id() == arg.get_id()))
            .filter_map(|arg| {
                let names = names_of(arg);
                let name = names
                    .iter()
                    .find(|name| typed.len() == 2 && *name == typed)
                    .or_else(|| {
                        names
                            .iter()
                            .find(|name| name.starts_with("--") && name.starts_with(typed))
                    })?;
                Some(Candidate {
                    value: name.clone(),
                    about: arg.get_help().map(ToString::to_string).unwrap_or_default(),
                })
            })
            .collect()
    }
}

/// True when an option may come without its value: `--pin`.
fn is_optional(arg: &Arg) -> bool {
    arg.get_num_args()
        .is_some_and(|range| range.min_values() == 0)
}

fn starting(mut candidates: Vec<Candidate>, typed: &str) -> Vec<Candidate> {
    candidates.retain(|candidate| candidate.value.starts_with(typed));
    candidates
}

/// Words that never change, such as the names of the shells.
fn fixed(words: &str) -> Vec<Candidate> {
    words
        .split(' ')
        .map(|word| Candidate {
            value: word.to_string(),
            about: String::new(),
        })
        .collect()
}

/// The files that start with `typed`, as they are written: `~/Desk` gives
/// `~/Desktop/`. A folder ends with a slash. Hidden ones only when asked.
pub fn files(typed: &str) -> Vec<Candidate> {
    let (folder, start) = match typed.rfind('/') {
        Some(at) => typed.split_at(at + 1),
        None => ("", typed),
    };
    let place = match (folder.strip_prefix("~/"), std::env::var_os("HOME")) {
        (Some(rest), Some(home)) => Path::new(&home).join(rest),
        _ if folder.is_empty() => ".".into(),
        _ => folder.into(),
    };
    let mut found: Vec<Candidate> = std::fs::read_dir(place)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            if !name.starts_with(start) || (name.starts_with('.') && !start.starts_with('.')) {
                return None;
            }
            let slash = if entry.path().is_dir() { "/" } else { "" };
            Some(Candidate {
                value: format!("{folder}{name}{slash}"),
                about: String::new(),
            })
        })
        .collect();
    found.sort_by(|a, b| a.value.cmp(&b.value));
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli;
    use crate::lang::Lang;
    use crate::messages::Messages;

    fn values(line: &str) -> Vec<String> {
        split(line).into_iter().map(|word| word.value).collect()
    }

    /// What is offered for the last of `words`, by name.
    fn offered(words: &[&str]) -> Vec<String> {
        let m = Messages::new(Lang::En);
        let mut root = cli::command(&m, String::new());
        root.build();
        let sources = Sources::without_store(&m);
        match Line::read(&root, words).offer(&sources, &root, words.last().unwrap()) {
            Offer::Words(found) => found.into_iter().map(|found| found.value).collect(),
            Offer::Files => vec!["FILES".to_string()],
            Offer::Program(index) => vec![format!("PROGRAM {index}")],
        }
    }

    #[test]
    fn a_line_is_cut_as_a_shell_does() {
        assert_eq!(values("chjave show a"), ["chjave", "show", "a"]);
        assert_eq!(values("chjave  show "), ["chjave", "show", ""]);
        assert_eq!(values(r"show mon\ compte"), ["show", "mon compte"]);
        assert_eq!(values(r#"show "mon co"#), ["show", "mon co"]);
        assert_eq!(values(r#"a"b c"'d \e' "$\"x""#), [r"ab cd \e", "$\"x"]);
        assert_eq!(values(""), [""]);
        assert_eq!(values("été "), ["été", ""]);
        let words = split("chjave show 'mon co");
        assert_eq!(words[2].quote, Some('\''));
        assert_eq!((words[2].start, words[2].end), (12, 19));
        assert_eq!(split("a 'b'")[1].quote, None);
    }

    #[test]
    fn chjave_is_found_behind_other_words() {
        let words = split("sudo -u ada /opt/bin/chjave show ");
        assert_eq!(from_program(&words)[1].value, "show");
        let words = split("cj show ");
        assert_eq!(from_program(&words)[1].value, "show");
    }

    #[test]
    fn commands_and_fixed_values_are_offered() {
        assert!(offered(&[""]).contains(&"restore".to_string()));
        assert_eq!(offered(&["sta"]), ["status"]);
        assert_eq!(offered(&["show", "x", "--field", "us"]), ["username"]);
        assert_eq!(offered(&["show", "--field=us"]), ["--field=username"]);
        assert_eq!(offered(&["completion", ""]), ["zsh", "bash", "fish"]);
        assert_eq!(offered(&["help", "cod"]), ["codes"]);
        assert_eq!(offered(&["add", "--from-file", ""]), ["FILES"]);
        // A number is not something to choose, and `sync` takes nothing.
        assert!(offered(&["gen", "--length", ""]).is_empty());
        assert!(offered(&["sync", ""]).is_empty());
    }

    #[test]
    fn a_command_inside_another_is_read_too() {
        assert_eq!(offered(&["space", "l"]), ["list", "leave"]);
        assert_eq!(offered(&["space", "--json", "inv"]), ["invite"]);
        // Not a search: these words are no entry.
        assert!(offered(&["space", "nothing"]).is_empty());
        let options = offered(&["space", "leave", "clients", "--"]);
        assert!(options.contains(&"--force".to_string()), "{options:?}");
        let options = offered(&["space", "share", "clients", "--url", "x", "--"]);
        for gone in ["--url", "--name", "--owner"] {
            assert!(!options.contains(&gone.to_string()), "{gone}: {options:?}");
        }
        // A login, not a file as for `share --with`.
        assert!(offered(&["space", "share", "clients", "--with", ""]).is_empty());
        assert!(offered(&["space", "accept", "clients", "--fingerprint", ""]).is_empty());
    }

    #[test]
    fn options_that_no_longer_fit_are_left_out() {
        let options = offered(&["gen", "--pin", "4", "-"]);
        assert!(options.contains(&"--clip".to_string()), "{options:?}");
        for gone in ["--pin", "--length", "--no-symbols"] {
            assert!(!options.contains(&gone.to_string()), "{gone}: {options:?}");
        }
        assert!(!offered(&["gen", "--length", "8", "--"]).contains(&"--pin".to_string()));
        assert!(!offered(&["gen", "-c", "--"]).contains(&"--clip".to_string()));
        // `--with` may come again.
        assert_eq!(offered(&["env", "--with", "a", "--w"]), ["--with"]);
        // The short name only for who types it.
        assert_eq!(offered(&["gen", "-c"]), ["-c"]);
        // After `--`, a dash is a letter like another.
        assert!(offered(&["show", "--", "--"]).is_empty());
    }

    #[test]
    fn the_program_of_run_is_left_to_the_shell() {
        assert_eq!(offered(&["run", "--", ""]), ["PROGRAM 2"]);
        assert_eq!(offered(&["run", "npm", "run", "d"]), ["PROGRAM 1"]);
        let words = ["run", "--with", "mindlet/dev", "--", "npm", "--"];
        assert_eq!(offered(&words), ["PROGRAM 4"]);
        assert_eq!(offered(&["run", "--env-f"]), ["--env-file"]);
    }

    #[test]
    fn the_entry_is_read_among_the_options() {
        let m = Messages::new(Lang::En);
        let mut root = cli::command(&m, String::new());
        root.build();
        let line = Line::read(
            &root,
            &["restore", "-y", "--field", "url", "a/b", "--to", ""],
        );
        assert_eq!(line.positional("path"), Some("a/b"));
        let line = Line::read(&root, &["share", "--revoke", "ada", "clients", ""]);
        assert_eq!(line.positional("folder"), Some("clients"));
    }

    #[test]
    fn files_are_listed_as_they_are_typed() {
        let directory = tempfile::TempDir::new().unwrap();
        for name in ["ada.asc", "adele/x", ".hidden", "nour.asc"] {
            let file = directory.path().join(name);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, "").unwrap();
        }
        let root = directory.path().display();
        let found = |typed: &str| -> Vec<String> {
            files(&format!("{root}/{typed}"))
                .into_iter()
                .map(|file| file.value.replace(&format!("{root}/"), ""))
                .collect()
        };
        assert_eq!(found("ad"), ["ada.asc", "adele/"]);
        assert_eq!(found(""), ["ada.asc", "adele/", "nour.asc"]);
        assert_eq!(found("."), [".hidden"]);
        assert!(found("nowhere/x").is_empty());
    }
}
