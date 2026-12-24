//! What Chjave.app asks of the program it carries: `chjave __app …`.
//!
//! The app shows two things it does not do itself: the command in the
//! terminal ([`link`]), and the browsers (`crate::browser`). Everything it
//! shows, and everything its buttons do, goes through here, so that the
//! rules are written once.
//!
//!     __app status               how things stand
//!     __app link | unlink        the command in the terminal
//!     __app install <browser>    lets one browser ask Chjave
//!     __app uninstall <browser>  takes that away
//!     __app repair               at each start of the app: puts right what
//!                                was set up and no longer works, adds nothing
//!
//! Every answer but the one of `repair` is the whole state, as JSON, and
//! what went wrong as a word the app translates.

mod link;
mod shell;

use std::env;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::ValueEnum;
use serde::Serialize;

use crate::browser::install::{self, Browser, Place, State};
use crate::browser::{extension, this_program};
use link::Folders;

/// The first argument, not meant for people.
pub const COMMAND: &str = "__app";

#[derive(Serialize)]
struct AppState {
    /// This program.
    program: PathBuf,
    version: &'static str,
    /// The app runs from a disk image, or from where macOS puts an app it
    /// does not trust yet: a link to it would not last.
    is_passing: bool,
    command: CommandState,
    /// The browsers of this Mac.
    browsers: Vec<BrowserState>,
    extension: ExtensionState,
    problem: Option<Problem>,
}

#[derive(Serialize)]
struct CommandState {
    #[serde(flatten)]
    link: link::State,
    /// The line that makes the terminal look in the folder of the link, and
    /// the file of the shell it goes in.
    path_line: &'static str,
    path_file: &'static str,
}

#[derive(Serialize)]
struct BrowserState {
    browser: Browser,
    name: &'static str,
    /// The page that lists the extensions.
    page: &'static str,
    /// "off", "on" or "broken".
    state: &'static str,
    /// The program the browser starts, when it is not this one.
    other: Option<PathBuf>,
}

#[derive(Serialize)]
struct ExtensionState {
    folder: PathBuf,
    /// The copy is there, to be loaded by a browser.
    is_copied: bool,
}

#[derive(Debug, Serialize)]
struct Problem {
    /// "passing", "occupied" or "failed".
    kind: &'static str,
    /// The file it is about, or what macOS said.
    detail: String,
}

impl Problem {
    fn failed(error: impl ToString) -> Self {
        Self {
            kind: "failed",
            detail: error.to_string(),
        }
    }
}

/// Runs one of the words above. `arguments` starts after [`COMMAND`].
pub fn run(arguments: &[String]) -> ExitCode {
    let words: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let Some(home) = env::var_os("HOME").filter(|home| !home.is_empty()) else {
        return ExitCode::FAILURE;
    };
    let home = PathBuf::from(home);
    let support = home.join("Library/Application Support");
    let Ok(program) = this_program() else {
        return ExitCode::FAILURE;
    };

    if words == ["repair"] {
        repair(&program, &home, &support);
        return ExitCode::SUCCESS;
    }
    let shell = shell::shell();
    let folders = Folders::new(&home, shell::path_folders(&shell));
    let done = match words[..] {
        ["status"] => Ok(()),
        ["link"] => lasting(&program).and_then(|()| {
            link::make(&program, &folders).map_err(|refused| match refused {
                link::Refused::Occupied(path) => Problem {
                    kind: "occupied",
                    detail: path.display().to_string(),
                },
                link::Refused::Io(error) => Problem::failed(error),
            })
        }),
        ["unlink"] => link::remove(&program, &folders).map_err(Problem::failed),
        ["install", name] => match browser(name) {
            Some(browser) => lasting(&program).and_then(|()| set_up(browser, &support, &program)),
            None => return ExitCode::from(2),
        },
        ["uninstall", name] => match browser(name) {
            Some(browser) => install::uninstall(browser, &support)
                .and_then(|_| tidy_extension(&program, &support))
                .map_err(Problem::failed),
            None => return ExitCode::from(2),
        },
        _ => return ExitCode::from(2),
    };

    let state = look(program, &folders, &shell, &support, done.err());
    match serde_json::to_string(&state) {
        Ok(json) => {
            println!("{json}");
            ExitCode::SUCCESS
        }
        Err(_) => ExitCode::FAILURE,
    }
}

fn browser(name: &str) -> Option<Browser> {
    Browser::from_str(name, false).ok()
}

/// Refuses a place the app will not be in tomorrow.
fn lasting(program: &Path) -> Result<(), Problem> {
    match install::place(program) {
        Place::Lasting | Place::BuildFolder => Ok(()),
        Place::Passing => Err(Problem {
            kind: "passing",
            detail: program.display().to_string(),
        }),
    }
}

fn set_up(browser: Browser, support: &Path, program: &Path) -> Result<(), Problem> {
    // The extension first: once the browser knows Chjave, it is there.
    if let Some(shipped) = extension::shipped(program) {
        extension::copy(&shipped, &extension::folder()).map_err(|error| Problem {
            kind: match error.kind() {
                std::io::ErrorKind::AlreadyExists => "occupied",
                _ => "failed",
            },
            detail: extension::folder().display().to_string(),
        })?;
    }
    if browser.is_here(support) {
        install::install(browser, support, program).map_err(Problem::failed)?;
    }
    Ok(())
}

/// The copy of the extension goes with the last browser.
pub fn tidy_extension(program: &Path, support: &Path) -> std::io::Result<()> {
    let is_used = Browser::ALL
        .into_iter()
        .any(|browser| !matches!(install::state(browser, support), State::Absent | State::Off));
    match extension::shipped(program) {
        Some(shipped) if !is_used => extension::remove(&shipped, &extension::folder()),
        _ => Ok(()),
    }
}

/// Each start of the app. A failure is not said: nobody asked, and the
/// settings show how things stand.
fn repair(program: &Path, home: &Path, support: &Path) {
    // A build of a developer never takes the place of the real app.
    if install::place(program) != Place::Lasting {
        return;
    }
    let _ = link::repair(program, &Folders::new(home, None));
    for browser in Browser::ALL {
        let _ = install::repair(browser, support, program);
    }
    if let Some(shipped) = extension::shipped(program) {
        let _ = extension::update(&shipped, &extension::folder());
    }
}

fn look(
    program: PathBuf,
    folders: &Folders,
    shell: &Path,
    support: &Path,
    problem: Option<Problem>,
) -> AppState {
    let (path_line, path_file) = shell::path_line(shell);
    let folder = extension::folder();
    AppState {
        version: env!("CARGO_PKG_VERSION"),
        is_passing: install::place(&program) == Place::Passing,
        command: CommandState {
            link: link::state(&program, folders),
            path_line,
            path_file,
        },
        browsers: Browser::ALL
            .into_iter()
            .filter_map(|browser| {
                let (state, named) = match install::state(browser, support) {
                    State::Absent => return None,
                    State::Off => ("off", None),
                    State::On { program } => ("on", Some(program)),
                    State::Broken { program } => ("broken", program),
                };
                Some(BrowserState {
                    browser,
                    name: browser.label(),
                    page: browser.extensions_page(),
                    state,
                    other: named.filter(|named| *named != program),
                })
            })
            .collect(),
        extension: ExtensionState {
            is_copied: extension::shipped(&program)
                .is_some_and(|shipped| extension::is_ours(&shipped, &folder)),
            folder,
        },
        program,
        problem,
    }
}
