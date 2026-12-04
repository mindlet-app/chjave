//! `chjave gen`: a new password, printed, stored nowhere.
//!
//! The password goes to the standard output and the grey line that
//! describes it to the standard error, so `chjave gen | …` passes the
//! password alone. The strength is counted by the core, not guessed.
//!
//! The mockup has a third family, words ("tuile-rapide-orage…"). The core
//! has no word list yet, so there is no `--words` option here.

use chjave_core::generate::{Recipe, generate};
use serde::Serialize;

use super::{DOT, copied_line, copy, grouped, recipe};
use crate::cli::GenArgs;
use crate::context::Ctx;
use crate::exit::{Exit, Outcome};
use crate::messages::Messages;
use crate::style::Line;

#[derive(Serialize)]
struct GeneratedJson<'a> {
    password: &'a str,
    length: usize,
    entropy_bits: f64,
}

pub fn run(ctx: &Ctx, args: &GenArgs) -> Outcome {
    let m = &ctx.m;
    let recipe = recipe(&args.recipe);
    let generated = generate(&recipe);
    let password = generated.password.as_str();
    let is_pin = matches!(recipe, Recipe::Pin { .. });

    if args.clip {
        let seconds = copy(ctx, password)?;
        let what = if is_pin {
            m.pin_copied()
        } else {
            m.password_copied()
        };
        let then = format!(
            "{}{DOT}{}{DOT}{}",
            size(m, &recipe, password),
            m.bits(generated.entropy_bits),
            m.cleared_in(seconds)
        );
        ctx.err.line(copied_line(what, then));
    } else if ctx.json {
        ctx.print_json(&GeneratedJson {
            password,
            length: password.chars().count(),
            // One decimal is plenty, and reads better than 131.09177…
            entropy_bits: (generated.entropy_bits * 10.0).round() / 10.0,
        });
    } else {
        if ctx.out.is_terminal() {
            let shown = if is_pin {
                grouped(password)
            } else {
                password.to_string()
            };
            ctx.out.line(Line::new().strong(shown));
        } else {
            ctx.out.raw(password);
        }
        // The grey line is for a person. Nobody reads it in a log.
        if ctx.err.is_terminal() {
            ctx.err
                .line(Line::new().dim(describe(m, &recipe, password, generated.entropy_bits)));
        }
    }
    Ok(Exit::Ok)
}

/// "20 characters" or "6 digits".
fn size(m: &Messages, recipe: &Recipe, password: &str) -> String {
    let length = password.chars().count();
    match recipe {
        Recipe::Pin { .. } => m.digits(length),
        Recipe::Random { .. } => m.characters(length),
    }
}

/// What was made, in one line: its size, what it is made of, its strength.
pub fn describe(m: &Messages, recipe: &Recipe, password: &str, entropy_bits: f64) -> String {
    let size = size(m, recipe, password);
    let bits = m.bits(entropy_bits);
    match recipe {
        Recipe::Pin { .. } => format!("{size}{DOT}{bits}{DOT}{}", m.pin_advice()),
        Recipe::Random {
            digits, symbols, ..
        } => format!("{size}{DOT}{}{DOT}{bits}", m.families(*digits, *symbols)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Lang;

    #[test]
    fn describes_a_password_as_in_the_mockup() {
        let m = Messages::new(Lang::Fr);
        let recipe = Recipe::default();
        let generated = generate(&recipe);
        assert_eq!(
            describe(&m, &recipe, &generated.password, generated.entropy_bits),
            "20 caractères · lettres, chiffres, symboles · 131 bits"
        );
    }

    #[test]
    fn describes_a_pin_as_in_the_mockup() {
        let m = Messages::new(Lang::Fr);
        let recipe = Recipe::Pin { length: 6 };
        let generated = generate(&recipe);
        assert_eq!(
            describe(&m, &recipe, &generated.password, generated.entropy_bits),
            "6 chiffres · 20 bits · pour un code, pas pour un compte"
        );
    }
}
