//! `chjave`: the password store of `pass`, from the terminal.
//!
//! This file only decides who does the work. It reads the command line,
//! hands over to one command in `commands/`, then turns how it ended into
//! an exit code. Everything a command knows how to do comes from
//! `chjave-core`; what it says comes from `messages`.

mod app;
mod browser;
mod cli;
mod clipboard;
mod commands;
mod context;
mod dates;
mod errors;
mod exit;
mod history;
mod lang;
mod messages;
mod picker;
mod readers;
mod style;
mod suggest;

use std::env;
use std::process::ExitCode;

use clap::FromArgMatches;
use clap::error::ErrorKind;

use crate::cli::{Cli, Command};
use crate::context::{Ctx, Printer};
use crate::dates::Clock;
use crate::exit::{Exit, Failure, Outcome};
use crate::lang::Lang;
use crate::messages::Messages;
use crate::style::Paint;

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().collect();

    // The background process that clears the clipboard is this same
    // program: it must not read a command line or say anything.
    if arguments.get(1).map(String::as_str) == Some(clipboard::FORGET_COMMAND) {
        return match clipboard::forget_later() {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::FAILURE,
        };
    }

    // Started by a browser, for the extension: one question on the standard
    // input, one answer, and nothing for a person to read.
    if let Some(caller) = browser::caller(&arguments) {
        return browser::host::run(caller);
    }

    // Started by Chjave.app, for its settings: it says things in its own words.
    if arguments.get(1).map(String::as_str) == Some(app::COMMAND) {
        return app::run(&arguments[2..]);
    }

    let m = Messages::new(Lang::detect());

    // What a shell asks while completing a word: the entries, the folders.
    // Answered before the arguments are read, quickly, never on stderr.
    if arguments.get(1).map(String::as_str) == Some(commands::completion::ASK_COMMAND) {
        commands::completion::answer(&m, &arguments[2..]);
        return ExitCode::SUCCESS;
    }
    // Colour is settled before the arguments are read: a refused command
    // line is explained in the same colours as everything else.
    let no_color = arguments.iter().any(|argument| argument == "--no-color");
    let out = Printer::stdout(no_color);
    let err = Printer::stderr(no_color);

    let mut command = cli::command(&m, commands::help::overview(&m, out.paint()));
    let cli = match command
        .try_get_matches_from_mut(&arguments)
        .and_then(|matches| Cli::from_arg_matches(&matches))
    {
        Ok(cli) => cli,
        Err(error) if error.kind() == ErrorKind::DisplayHelp => {
            let help = error.render();
            if out.paint() == Paint::Nothing {
                out.raw(help.to_string().trim_end());
            } else {
                out.raw(help.ansi().to_string().trim_end());
            }
            return Exit::Ok.into();
        }
        Err(error) => {
            for line in cli::explain(&m, &error) {
                err.line(line);
            }
            return Exit::Usage.into();
        }
    };

    if cli.version {
        out.raw(concat!("chjave ", env!("CARGO_PKG_VERSION")));
        return Exit::Ok.into();
    }

    let ctx = Ctx {
        m,
        out,
        err,
        clock: Clock::system(),
        json: cli.json,
        no_input: cli.no_input,
        typed: typed(&arguments),
    };
    // The verb a suggestion is written with: an entry `run` cannot find
    // is one to look at with `show`.
    let verb = match &cli.command {
        Some(Command::Run(_) | Command::Env(_)) | None => "show",
        Some(command) => command.verb(),
    };
    match run(&ctx, &cli, &mut command) {
        Ok(exit) => exit.into(),
        Err(failure) => {
            errors::report(&ctx, verb, &failure);
            failure.exit().into()
        }
    }
}

fn run(ctx: &Ctx, cli: &Cli, command: &mut clap::Command) -> Outcome {
    match &cli.command {
        None => commands::pick::run(ctx, &cli.query),
        Some(Command::Show(args)) => commands::show::run(ctx, args),
        Some(Command::Otp(args)) => commands::otp::run(ctx, args),
        Some(Command::Ls(args)) => commands::ls::run(ctx, args),
        Some(Command::Add(args)) => commands::add::run(ctx, args),
        Some(Command::Edit(args)) => commands::edit::run(ctx, args),
        Some(Command::Mv(args)) => commands::mv::run(ctx, args),
        Some(Command::Rm(args)) => commands::rm::run(ctx, args),
        Some(Command::Log(args)) => commands::log::run(ctx, args),
        Some(Command::Restore(args)) => commands::restore::run(ctx, args),
        Some(Command::Share(args)) => commands::share::run(ctx, args),
        Some(Command::File(args)) => commands::file::run(ctx, args),
        Some(Command::Space(args)) => commands::space::run(ctx, args),
        Some(Command::Gen(args)) => commands::generate::run(ctx, args),
        Some(Command::Run(args)) => commands::run::run(ctx, args),
        Some(Command::Env(args)) => commands::env::run(ctx, args),
        Some(Command::Hook(args)) => commands::hook::run(ctx, args),
        Some(Command::Sync) => commands::sync::run(ctx),
        Some(Command::Status) => commands::status::run(ctx),
        Some(Command::Init(args)) => commands::init::run(ctx, args),
        Some(Command::Doctor) => commands::doctor::run(ctx),
        Some(Command::Mcp) => commands::mcp::run(ctx),
        Some(Command::Browser(args)) => commands::browser::run(ctx, args),
        Some(Command::Completion(args)) => commands::completion::run(ctx, args, command),
        Some(Command::Help(args)) => commands::help::run(ctx, args, command),
    }
    .map_err(|failure| match failure {
        // The core does not say which entry has no code; the command did.
        Failure::Core(chjave_core::Error::NoOtp) => match &cli.command {
            Some(Command::Otp(args)) => Failure::NoOtp {
                path: args.path.clone(),
            },
            Some(Command::Show(args)) => Failure::NoOtp {
                path: args.path.clone(),
            },
            _ => Failure::Core(chjave_core::Error::NoOtp),
        },
        other => other,
    })
}

/// The command as it was typed, to say "run it again". Only the words of
/// the command line: it never holds a secret, since no option takes one.
fn typed(arguments: &[String]) -> String {
    let mut words = vec!["chjave".to_string()];
    words.extend(arguments.iter().skip(1).map(|argument| {
        if argument.contains(char::is_whitespace) {
            format!("'{argument}'")
        } else {
            argument.clone()
        }
    }));
    words.join(" ")
}
