//! `chjave browser`: let the browsers of this Mac ask Chjave for a password.
//!
//! `install` writes one small file for each browser, `uninstall` takes it
//! away, `status` (the default) only looks. The extension itself is added
//! by the person, in the browser: no program can do that for them.

use std::env;
use std::path::{Path, PathBuf};

use serde::Serialize;

use super::DOT;
use crate::app;
use crate::browser::install::{self, Browser, Place, State};
use crate::browser::{extension, this_program};
use crate::cli::{BrowserAction, BrowserArgs};
use crate::context::{self, Ctx};
use crate::exit::{Exit, Failure, Outcome};
use crate::style::Line;

#[derive(Serialize)]
struct BrowserJson {
    browser: Browser,
    /// "on", "off", "broken" or "absent".
    state: &'static str,
    /// The file the browser reads.
    file: PathBuf,
    /// The program the file names.
    program: Option<PathBuf>,
}

pub fn run(ctx: &Ctx, args: &BrowserArgs) -> Outcome {
    if !cfg!(target_os = "macos") {
        return Err(Failure::message(ctx.m.browser_mac_only()));
    }
    let support = support(ctx)?;
    let named = !args.browsers.is_empty();
    let browsers: Vec<Browser> = if named {
        args.browsers.clone()
    } else {
        Browser::ALL
            .into_iter()
            .filter(|browser| browser.is_here(&support))
            .collect()
    };
    if browsers.is_empty() {
        return Err(Failure::not_found(ctx.m.browser_none()));
    }

    match args.action {
        BrowserAction::Status => {}
        BrowserAction::Install => install_all(ctx, &support, &browsers)?,
        BrowserAction::Uninstall => {
            for browser in &browsers {
                install::uninstall(*browser, &support)
                    .map_err(|error| not_written(ctx, *browser, &error))?;
            }
            let _ = this_program().and_then(|program| app::tidy_extension(&program, &support));
        }
    }

    let states: Vec<(Browser, State)> = browsers
        .into_iter()
        .map(|browser| (browser, install::state(browser, &support)))
        .collect();
    if ctx.json {
        print_json(ctx, &support, &states);
    } else {
        print(ctx, args.action, &support, &states);
    }
    let broken = states
        .iter()
        .any(|(_, state)| matches!(state, State::Broken { .. }));
    let missing = args.action == BrowserAction::Install
        && states.iter().any(|(_, state)| *state == State::Absent);
    Ok(if broken || missing {
        Exit::Error
    } else {
        Exit::Ok
    })
}

fn install_all(ctx: &Ctx, support: &Path, browsers: &[Browser]) -> Result<(), Failure> {
    let program = this_program().map_err(|error| Failure::Core(error.into()))?;
    match install::place(&program) {
        Place::Lasting => {}
        Place::BuildFolder => ctx.err.line(
            Line::warn()
                .strong(ctx.m.browser_build_folder())
                .dim(format!("{DOT}cargo install --path crates/chjave-cli")),
        ),
        Place::Passing => {
            return Err(Failure::with_detail(
                ctx.m.browser_passing_place(),
                context::tilde(&program),
            ));
        }
    }
    // The app brings the extension along; a `chjave` alone does not.
    if let Some(shipped) = extension::shipped(&program) {
        extension::copy(&shipped, &extension::folder()).map_err(|error| {
            Failure::with_detail(
                ctx.m
                    .browser_no_extension(&context::tilde(&extension::folder())),
                error.to_string(),
            )
        })?;
    }
    for browser in browsers {
        // Asked for by name, and not on this Mac: said below, not created.
        if browser.is_here(support) {
            install::install(*browser, support, &program)
                .map_err(|error| not_written(ctx, *browser, &error))?;
        }
    }
    Ok(())
}

fn support(ctx: &Ctx) -> Result<PathBuf, Failure> {
    env::var_os("HOME")
        .filter(|home| !home.is_empty())
        .map(|home| Path::new(&home).join("Library/Application Support"))
        .ok_or_else(|| Failure::with_detail(ctx.m.unexpected(), "HOME"))
}

fn not_written(ctx: &Ctx, browser: Browser, error: &std::io::Error) -> Failure {
    Failure::with_detail(
        ctx.m.browser_not_written(browser.label()),
        error.to_string(),
    )
}

fn print(ctx: &Ctx, action: BrowserAction, support: &Path, states: &[(Browser, State)]) {
    let m = &ctx.m;
    for (browser, state) in states {
        let line = match state {
            State::On { .. } => Line::ok(),
            State::Broken { .. } => Line::fail(),
            State::Off | State::Absent => Line::mark("·"),
        };
        let said = match state {
            State::On { .. } => m.browser_on(),
            State::Off => m.browser_off(),
            State::Absent => m.browser_absent(),
            State::Broken { .. } => m.browser_broken(),
        };
        ctx.out
            .line(line.strong(browser.label()).dim(format!("{DOT}{said}")));
        // The one file Chjave writes there: said, so that it can be read.
        match state {
            State::On { .. } if action == BrowserAction::Install => ctx
                .out
                .line(Line::more().dim(context::tilde(&browser.file(support)))),
            State::On { program }
            | State::Broken {
                program: Some(program),
            } => ctx.out.line(Line::more().dim(context::tilde(program))),
            _ => {}
        }
    }

    let first_on = states
        .iter()
        .find(|(_, state)| matches!(state, State::On { .. }));
    let to_repair = states
        .iter()
        .any(|(_, state)| matches!(state, State::Off | State::Broken { .. }));
    match (action, first_on) {
        (BrowserAction::Install, Some((browser, _))) => {
            ctx.out.blank();
            ctx.out.line(Line::more().dim(m.browser_next()));
            // The copy of the one the app brought, else the one of the project.
            let folder = extension::folder();
            let folder = if folder.is_dir() {
                context::tilde(&folder)
            } else {
                "browser/extension".to_string()
            };
            for step in m.browser_steps(browser.extensions_page(), &folder) {
                ctx.out.line(Line::more().text(format!("  {step}")));
            }
        }
        (BrowserAction::Status, _) if to_repair => {
            ctx.out.blank();
            ctx.out.line(
                Line::more()
                    .dim(m.browser_to_install())
                    .text("chjave browser install"),
            );
        }
        _ => {}
    }
}

fn print_json(ctx: &Ctx, support: &Path, states: &[(Browser, State)]) {
    let list: Vec<BrowserJson> = states
        .iter()
        .map(|(browser, state)| BrowserJson {
            browser: *browser,
            state: match state {
                State::Absent => "absent",
                State::Off => "off",
                State::On { .. } => "on",
                State::Broken { .. } => "broken",
            },
            file: browser.file(support),
            program: match state {
                State::On { program } => Some(program.clone()),
                State::Broken { program } => program.clone(),
                State::Absent | State::Off => None,
            },
        })
        .collect();
    ctx.print_json(&list);
}
