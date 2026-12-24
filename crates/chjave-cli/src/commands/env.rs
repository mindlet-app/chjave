//! `chjave env`: the variables of `chjave run`, for a shell or direnv.
//!
//! In a pipe it prints `export NAME='value'` lines, for
//! `eval "$(chjave env)"` or a `.envrc` that does the same. On a terminal
//! the values are masked, as `show` masks a password, unless `--reveal`.
//!
//! With direnv, `chjave hook direnv` does it and watches the file.
//!
//! A shell gives a few variables a meaning of its own: `PROMPT_COMMAND` is
//! a command, run at each prompt. A project file could run anything with
//! those, so they are refused here.
//!
//! A key file cannot be given this way: once the shell has it, nobody is
//! left to remove it. `chjave run` gives those.

use chjave_core::dev::{export_line, is_run_by_shells};
use serde::Serialize;

use super::MASK;
use super::run::{Variable, resolve};
use crate::cli::EnvArgs;
use crate::context::Ctx;
use crate::exit::{Exit, Failure, Outcome};
use crate::style::Line;

/// The width of the column of names on a terminal.
const NAMES: usize = 24;

pub fn run(ctx: &Ctx, args: &EnvArgs) -> Outcome {
    let m = &ctx.m;
    let variables = resolve(ctx, &args.source)?;
    if let Some(file) = variables
        .iter()
        .find(|v| v.source.as_ref().is_some_and(|s| s.file.is_some()))
    {
        return Err(Failure::with_detail(
            m.env_no_files(&file.name),
            m.env_no_files_hint(),
        ));
    }
    if let Some(variable) = variables
        .iter()
        .find(|v| is_run_by_shells(&v.name, &v.value))
    {
        return Err(Failure::with_detail(
            m.env_run_by_shell(&variable.name),
            m.env_run_by_shell_hint(),
        ));
    }

    if ctx.json {
        let list: Vec<Json> = variables
            .iter()
            .map(|variable| Json::of(variable, args.reveal))
            .collect();
        ctx.print_json(&list);
    } else if args.reveal || !ctx.out.is_terminal() {
        for variable in &variables {
            ctx.out.raw(&export_line(&variable.name, &variable.value));
        }
    } else {
        for variable in &variables {
            let row = Line::field(2, &variable.name, NAMES);
            ctx.out.line(match (&variable.source, &variable.template) {
                (Some(source), _) => {
                    row.text(MASK)
                        .dim(format!("  chjave://{}#{}", source.path, source.part.name()))
                }
                (None, Some(template)) => row.text(MASK).dim(format!("  {template}")),
                (None, None) => row.text(variable.value.as_str()),
            });
        }
        ctx.out.blank();
        ctx.out.line(Line::new().text("  ").dim(m.env_hint()));
    }
    Ok(Exit::Ok)
}

/// What `--json` prints: the values only with `--reveal`.
#[derive(Serialize)]
struct Json<'a> {
    name: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    part: Option<&'static str>,
    /// How the file writes a value made of others.
    #[serde(skip_serializing_if = "Option::is_none")]
    template: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    value: Option<&'a str>,
}

impl<'a> Json<'a> {
    fn of(variable: &'a Variable, reveal: bool) -> Self {
        let source = variable.source.as_ref();
        Json {
            name: &variable.name,
            path: source.map(|source| source.path.as_str()),
            part: source.map(|source| source.part.name()),
            template: variable.template.as_deref(),
            // A value written in the file is not a secret: always there.
            // One made of a secret, or of the environment, may be.
            value: (reveal || (source.is_none() && variable.template.is_none()))
                .then_some(variable.value.as_str()),
        }
    }
}
