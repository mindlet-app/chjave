//! One file per command, and the few gestures they share.
//!
//! A command is a thin layer: it asks the core for facts, then says them
//! in the layout of the mockups. No rule about passwords lives here.

pub mod add;
pub mod browser;
pub mod completion;
pub mod doctor;
pub mod edit;
pub mod env;
pub mod file;
pub mod generate;
pub mod help;
pub mod hook;
pub mod init;
pub mod log;
pub mod ls;
pub mod mcp;
pub mod mv;
pub mod otp;
pub mod pick;
mod places;
mod question;
pub mod restore;
pub mod rm;
pub mod run;
pub mod share;
pub mod show;
pub mod space;
pub mod status;
pub mod sync;

use chjave_core::generate::Recipe;

use crate::cli::RecipeArgs;
use crate::clipboard;
use crate::context::Ctx;
use crate::exit::Failure;
use crate::style::Line;

/// The mask of a hidden password: always 16 dots, so that it says nothing
/// about the length of what it hides.
pub const MASK: &str = "••••••••••••••••";

/// The separator between the parts of a line: "copied · cleared in 45 s".
pub const DOT: &str = " · ";

/// Copies a secret to the clipboard. Returns after how many seconds it
/// will be cleared.
pub fn copy(ctx: &Ctx, text: &str) -> Result<u64, Failure> {
    clipboard::copy_secret(text)
        .map_err(|error| Failure::with_detail(ctx.m.clipboard_failed(), error.to_string()))
}

/// The line that says a copy was made: what is in the clipboard, and what
/// will happen to it. `what` is strong, `then` is the greyed rest.
pub fn copied_line(what: String, then: String) -> Line {
    Line::ok().strong(what).dim(format!("{DOT}{then}"))
}

/// The recipe the options describe. Without any option: 20 characters,
/// letters, digits and symbols.
pub fn recipe(args: &RecipeArgs) -> Recipe {
    match args.pin {
        Some(length) => Recipe::Pin { length },
        None => Recipe::Random {
            length: args.length.unwrap_or(20),
            digits: !args.no_digits,
            symbols: !args.no_symbols,
            avoid_lookalikes: args.no_lookalikes,
        },
    }
}

/// Digits in groups, easier to read and to type: "482 913", "4072 1583".
/// A length that does not split evenly is left as it is.
pub fn grouped(digits: &str) -> String {
    let size = match digits.len() {
        length if length > 3 && length % 3 == 0 => 3,
        length if length > 4 && length % 4 == 0 => 4,
        _ => return digits.to_string(),
    };
    digits
        .as_bytes()
        .chunks(size)
        .map(|group| String::from_utf8_lossy(group).into_owned())
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_digits() {
        assert_eq!(grouped("482913"), "482 913");
        assert_eq!(grouped("40721583"), "4072 1583");
        assert_eq!(grouped("4072"), "4072");
        assert_eq!(grouped("1234567"), "1234567");
    }

    #[test]
    fn the_mask_has_sixteen_dots() {
        assert_eq!(MASK.chars().count(), 16);
    }

    #[test]
    fn the_default_recipe_is_the_one_of_the_core() {
        let args = RecipeArgs {
            length: None,
            no_symbols: false,
            no_digits: false,
            no_lookalikes: false,
            pin: None,
        };
        assert_eq!(recipe(&args), Recipe::default());
    }
}
