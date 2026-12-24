//! The completion for fish.
//!
//! fish does the rest well: it draws the descriptions, quotes what it
//! writes, and finds a word by its letters. It only needs the candidates.

use std::fmt::Write as _;

use super::line::{Line, Offer, from_program, split};
use super::{Sources, one_line};

/// `commandline -cp` gives the command being typed, up to the cursor, as it
/// was typed.
pub const SCRIPT: &str = r#"# The completion of chjave, written by `chjave completion fish`.
# What was typed is sent to chjave, which answers what can come next: names
# only, nothing is decrypted.
function __chjave_complete
    set -l typed (commandline -cp)
    set -lx COMP_LINE "$typed"
    set -l answer (command chjave __complete fish 2>/dev/null)
    switch "$answer[1]"
        case words
            set -e answer[1]
            for candidate in $answer
                printf '%s\n' $candidate
            end
        case files
            __fish_complete_path (commandline -ct)
        case 'program *'
            # After `chjave run --`, a program completes as it would alone.
            complete -C (string replace 'program ' '' -- "$answer[1]")
    end
end

complete -c chjave -f -k -a '(__chjave_complete)'
"#;

/// The first line says what follows: `words`, one per line, the value and
/// what it is, separated by a tab; or nothing after `files`, or after
/// `program` and what was typed of it.
pub fn answer(sources: &Sources, root: &clap::Command, typed: &str) -> String {
    let words = split(typed);
    let words = from_program(&words);
    let values: Vec<&str> = words
        .iter()
        .skip(1)
        .map(|word| word.value.as_str())
        .collect();
    let Some(current) = values.last() else {
        return String::new();
    };
    match Line::read(root, &values).offer(sources, root, current) {
        Offer::Files => "files\n".to_string(),
        Offer::Program(index) => {
            let start = words[index + 1].start;
            format!("program {}\n", one_line(&typed[start..]))
        }
        Offer::Words(found) => {
            let mut text = "words\n".to_string();
            for candidate in found {
                let _ = writeln!(
                    text,
                    "{}\t{}",
                    one_line(&candidate.value),
                    one_line(&candidate.about)
                );
            }
            text
        }
    }
}
