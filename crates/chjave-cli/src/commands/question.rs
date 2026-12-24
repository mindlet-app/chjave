//! One question at a time, in the flow of the terminal.
//!
//! Call these only when `Ctx::can_ask` says somebody is there to answer:
//! [`confirm`] checks it by itself, and says what a script can do instead.

use std::io::{self, BufRead, Write};

use crate::context::Ctx;
use crate::exit::{Exit, Failure};
use crate::style::{Line, Paint, Role};

/// Asks for a yes before something that cannot be taken lightly; no is the
/// default. `yes` is the `--yes` of a script, which answers in advance.
/// With nobody to answer and no `--yes`, nothing is done and the error says
/// which option would.
pub fn confirm(ctx: &Ctx, question: &str, yes: bool) -> Result<bool, Failure> {
    if yes {
        return Ok(true);
    }
    if !ctx.can_ask() {
        return Err(Failure::Usage(ctx.m.needs_yes()));
    }
    ctx.err.blank();
    let answer = ask_yes(ctx, question, false)?;
    if !answer {
        ctx.err.line(Line::new().dim(ctx.m.nothing_changed()));
    }
    Ok(answer)
}

/// Asks a yes-or-no question on the terminal. Enter alone takes the
/// default, shown in capital in "[Y/n]".
pub fn ask_yes(ctx: &Ctx, question: &str, default: bool) -> Result<bool, Failure> {
    let m = &ctx.m;
    let choices = m.yes_no_choices(default);
    loop {
        let answer = ask(ctx, question, &choices)?;
        let answer = answer.trim().to_lowercase();
        if answer.is_empty() {
            return Ok(default);
        }
        if let Some(yes) = m.read_yes_no(&answer) {
            return Ok(yes);
        }
    }
}

/// Asks for a number from 1 to `count`.
pub fn ask_number(ctx: &Ctx, question: &str, count: usize) -> Result<usize, Failure> {
    loop {
        let answer = ask(ctx, question, &format!("[1-{count}]"))?;
        if let Ok(number) = answer.trim().parse::<usize>()
            && (1..=count).contains(&number)
        {
            return Ok(number);
        }
    }
}

/// Asks for a line of text, until there is one.
pub fn ask_text(ctx: &Ctx, question: &str) -> Result<String, Failure> {
    loop {
        let answer = ask(ctx, question, "")?;
        let answer = answer.trim();
        if !answer.is_empty() {
            return Ok(answer.to_string());
        }
    }
}

/// Writes a question with its accent `?`, reads one line, then greys the
/// question: a question already answered no longer asks for attention.
pub fn ask(ctx: &Ctx, question: &str, choices: &str) -> Result<String, Failure> {
    let line = |live: bool| {
        let badge = if live { Role::Good } else { Role::Dim };
        Line::new()
            .push(badge, " ? ")
            .text(format!(" {question} "))
            .dim(if choices.is_empty() {
                String::new()
            } else {
                format!("{choices} ")
            })
    };
    ctx.err.prompt(line(true));

    let mut answer = String::new();
    let read = io::stdin().lock().read_line(&mut answer);
    if !matches!(read, Ok(count) if count > 0) {
        // The input was closed: there is nobody to answer.
        ctx.err.blank();
        return Err(Failure::Quiet(Exit::Error));
    }
    if ctx.err.paint() != Paint::Nothing {
        // Go up one line, erase it, and write it again, greyed.
        let _ = write!(io::stderr(), "\x1b[1A\r\x1b[2K");
        ctx.err.line(line(false).text(answer.trim()));
    }
    Ok(answer)
}
