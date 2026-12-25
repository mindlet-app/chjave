//! The command line itself: which commands and options exist.
//!
//! The `clap` crate reads the arguments into the types below. Their names
//! are the machine interface: they are in English and never translated.
//!
//! What a person reads in `--help` is translated. `clap` has no notion of
//! language, so the sentences are not written here: [`command`] takes them
//! from the message catalogue and attaches them to each command and option
//! before the arguments are read.

use clap::error::{ContextKind, ContextValue, ErrorKind};
use clap::{Arg, ArgAction, Args, CommandFactory, Parser, Subcommand, ValueEnum};

use crate::browser::install::Browser;
use crate::commands::edit::EditArgs;
use crate::commands::file::FileArgs;
use crate::commands::log::LogArgs;
use crate::commands::mv::MvArgs;
use crate::commands::restore::RestoreArgs;
use crate::commands::rm::RmArgs;
use crate::commands::share::ShareArgs;
use crate::commands::space::SpaceArgs;
use crate::messages::Messages;
use crate::style::Line;

#[derive(Parser, Debug)]
#[command(
    name = "chjave",
    disable_help_flag = true,
    disable_help_subcommand = true,
    disable_version_flag = true,
    subcommand_precedence_over_arg = true
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Command>,

    /// A few letters: the selector opens already filtered.
    #[arg(value_name = "QUERY")]
    pub query: Vec<String>,

    #[arg(long, global = true)]
    pub json: bool,

    #[arg(long, global = true)]
    pub no_input: bool,

    #[arg(long, global = true)]
    pub no_color: bool,

    #[arg(short = 'V', long)]
    pub version: bool,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    Show(ShowArgs),
    Otp(OtpArgs),
    Ls(LsArgs),
    Add(AddArgs),
    Edit(EditArgs),
    Gen(GenArgs),
    Mv(MvArgs),
    Rm(RmArgs),
    Log(LogArgs),
    Restore(RestoreArgs),
    Share(ShareArgs),
    File(FileArgs),
    Space(SpaceArgs),
    Run(RunArgs),
    Env(EnvArgs),
    Hook(HookArgs),
    Sync,
    Status,
    Init(InitArgs),
    Doctor,
    Mcp,
    Browser(BrowserArgs),
    Completion(CompletionArgs),
    Help(HelpArgs),
}

impl Command {
    /// The word typed for this command, to write "chjave show …" in a
    /// suggestion.
    pub fn verb(&self) -> &'static str {
        match self {
            Command::Show(_) => "show",
            Command::Otp(_) => "otp",
            Command::Ls(_) => "ls",
            Command::Add(_) => "add",
            Command::Edit(_) => "edit",
            Command::Gen(_) => "gen",
            Command::Mv(_) => "mv",
            Command::Rm(_) => "rm",
            Command::Log(_) => "log",
            Command::Restore(_) => "restore",
            Command::Share(_) => "share",
            Command::File(args) => args.action.verb(),
            Command::Space(_) => "space",
            Command::Run(_) => "run",
            Command::Env(_) => "env",
            Command::Hook(_) => "hook",
            Command::Sync => "sync",
            Command::Status => "status",
            Command::Init(_) => "init",
            Command::Doctor => "doctor",
            Command::Mcp => "mcp",
            Command::Browser(_) => "browser",
            Command::Completion(_) => "completion",
            Command::Help(_) => "help",
        }
    }
}

#[derive(Args, Debug)]
pub struct ShowArgs {
    #[arg(value_name = "PATH")]
    pub path: String,

    #[arg(long)]
    pub reveal: bool,

    #[arg(short, long, conflicts_with = "json")]
    pub clip: bool,

    // The values are listed in the translated help, not by `clap`.
    #[arg(
        long,
        value_enum,
        value_name = "NAME",
        hide_possible_values = true,
        conflicts_with = "json"
    )]
    pub field: Option<Field>,
}

/// The fields `show --field` can print alone.
#[derive(ValueEnum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Password,
    Username,
    Url,
    // The current two-factor code, never the secret it comes from.
    Otp,
    Notes,
    /// The variable of a secret for developers.
    Env,
    Expires,
}

impl Field {
    /// In the order they are shown and changed.
    pub const ALL: [Field; 7] = [
        Field::Password,
        Field::Username,
        Field::Url,
        Field::Otp,
        Field::Env,
        Field::Expires,
        Field::Notes,
    ];

    /// The name as typed after `--field`.
    pub fn name(self) -> &'static str {
        match self {
            Field::Password => "password",
            Field::Username => "username",
            Field::Url => "url",
            Field::Otp => "otp",
            Field::Notes => "notes",
            Field::Env => "env",
            Field::Expires => "expires",
        }
    }
}

#[derive(Args, Debug)]
pub struct OtpArgs {
    #[arg(value_name = "PATH")]
    pub path: String,

    #[arg(short, long, conflicts_with = "json")]
    pub clip: bool,
}

#[derive(Args, Debug)]
pub struct LsArgs {
    #[arg(value_name = "FOLDER")]
    pub folder: Option<String>,
}

/// How to make a password. Shared by `gen` and `add`.
#[derive(Args, Debug, Clone)]
pub struct RecipeArgs {
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u32).range(1..=256))]
    pub length: Option<u32>,

    #[arg(long)]
    pub no_symbols: bool,

    #[arg(long)]
    pub no_digits: bool,

    #[arg(long)]
    pub no_lookalikes: bool,

    #[arg(
        long,
        value_name = "N",
        num_args = 0..=1,
        default_missing_value = "6",
        value_parser = clap::value_parser!(u32).range(1..=256),
        conflicts_with_all = ["length", "no_symbols", "no_digits", "no_lookalikes"]
    )]
    pub pin: Option<u32>,
}

#[derive(Args, Debug)]
pub struct GenArgs {
    #[command(flatten)]
    pub recipe: RecipeArgs,

    #[arg(short, long, conflicts_with = "json")]
    pub clip: bool,
}

#[derive(Args, Debug)]
pub struct AddArgs {
    #[arg(value_name = "PATH")]
    pub path: Option<String>,

    #[arg(long, visible_alias = "username", value_name = "NAME")]
    pub user: Option<String>,

    #[arg(long, value_name = "ADDRESS")]
    pub url: Option<String>,

    #[arg(long, conflicts_with = "password_stdin")]
    pub r#gen: bool,

    #[arg(long)]
    pub password_stdin: bool,

    #[arg(long)]
    pub otp_stdin: bool,

    #[arg(long, value_name = "NAME")]
    pub env: Option<String>,

    /// The whole entry from a file, kept as is: a key file.
    #[arg(
        long,
        value_name = "FILE",
        conflicts_with_all = ["gen", "password_stdin", "otp_stdin", "user", "url", "env", "expires"]
    )]
    pub from_file: Option<std::path::PathBuf>,

    #[arg(long, value_name = "DATE")]
    pub expires: Option<String>,

    #[command(flatten)]
    pub recipe: RecipeArgs,

    #[arg(short, long)]
    pub clip: bool,
}

/// Which secrets a program gets. Shared by `run` and `env`.
#[derive(Args, Debug, Clone)]
pub struct SourceArgs {
    /// `.env.chjave` in the current folder when nothing is said.
    #[arg(long, value_name = "FILE")]
    pub env_file: Option<std::path::PathBuf>,

    /// An entry, or a folder of entries, given under their own `env:` name.
    #[arg(long = "with", value_name = "PATH")]
    pub with: Vec<String>,
}

#[derive(Args, Debug)]
pub struct RunArgs {
    #[command(flatten)]
    pub source: SourceArgs,

    /// The program and its arguments, after `--`.
    #[arg(
        value_name = "COMMAND",
        required = true,
        num_args = 1..,
        trailing_var_arg = true,
        allow_hyphen_values = true
    )]
    pub command: Vec<String>,
}

#[derive(Args, Debug)]
pub struct EnvArgs {
    #[command(flatten)]
    pub source: SourceArgs,

    #[arg(long)]
    pub reveal: bool,
}

#[derive(Args, Debug)]
pub struct HookArgs {
    #[arg(value_enum, value_name = "TOOL")]
    pub tool: HookTool,
}

/// The tools `hook` writes for.
#[derive(ValueEnum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum HookTool {
    Direnv,
}

#[derive(Args, Debug)]
pub struct InitArgs {
    #[arg(long, value_name = "KEY")]
    pub key: Option<String>,

    #[arg(long, conflicts_with = "clone")]
    pub no_git: bool,

    /// Bring an existing store from a Git address.
    #[arg(long, value_name = "URL")]
    pub clone: Option<String>,

    /// Import a key from a backup file before anything else.
    #[arg(long, value_name = "FILE")]
    pub import_key: Option<std::path::PathBuf>,
}

#[derive(Args, Debug)]
pub struct BrowserArgs {
    // Like the fields of `show`, the values are in the translated help.
    #[arg(
        value_enum,
        value_name = "ACTION",
        default_value = "status",
        hide_possible_values = true,
        hide_default_value = true
    )]
    pub action: BrowserAction,

    /// Those of this Mac when none is named.
    #[arg(value_enum, value_name = "BROWSER", hide_possible_values = true)]
    pub browsers: Vec<Browser>,
}

#[derive(ValueEnum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrowserAction {
    Status,
    Install,
    Uninstall,
}

#[derive(Args, Debug)]
pub struct CompletionArgs {
    // The shells are listed in the translated help, not by `clap`.
    #[arg(value_enum, value_name = "SHELL", hide_possible_values = true)]
    pub shell: Shell,
}

/// The shells `completion` writes for.
#[derive(ValueEnum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shell {
    Zsh,
    Bash,
    Fish,
}

#[derive(Args, Debug)]
pub struct HelpArgs {
    #[arg(value_name = "TOPIC")]
    pub topic: Option<String>,
}

/// The command line, ready to read arguments, speaking the language of
/// `m`. `overview` is the first screen of help, drawn by `commands::help`.
pub fn command(m: &Messages, overview: String) -> clap::Command {
    let help = Arg::new("help")
        .short('h')
        .long("help")
        .action(ArgAction::Help)
        .global(true)
        .help(m.option_help("", "help"));

    Cli::command()
        .override_help(overview)
        .arg(help)
        .mut_args(|arg| translate_arg(m, "", arg))
        .mut_subcommands(|sub| {
            let name = sub.get_name().to_string();
            translate(m, sub, &name)
        })
}

/// `name` is what is typed to reach the command: "show", "space share".
fn translate(m: &Messages, command: clap::Command, name: &str) -> clap::Command {
    let command = command
        .about(m.command_about(name))
        .help_template(template(m, name))
        .mut_args(|arg| translate_arg(m, name, arg));
    if !command.has_subcommands() {
        return command;
    }
    command
        .subcommand_help_heading(m.help_actions())
        .mut_subcommands(|sub| {
            let name = format!("{name} {}", sub.get_name());
            translate(m, sub, &name)
        })
}

fn translate_arg(m: &Messages, command: &str, arg: Arg) -> Arg {
    let heading = if arg.is_positional() {
        m.help_arguments()
    } else {
        m.help_options()
    };
    let help = m.option_help(command, arg.get_id().as_str());
    arg.help(help).help_heading(heading)
}

/// The shape of `chjave <command> --help`: what it does, examples first
/// (clig.dev: "lead with examples"), then the exact syntax.
fn template(m: &Messages, command: &str) -> String {
    let mut text = String::from("{about}\n\n");
    let examples = m.command_examples(command);
    if !examples.is_empty() {
        text.push_str(&format!("{}\n", m.help_examples()));
        // The explanations line up after the longest example.
        let width = examples
            .iter()
            .map(|(example, _)| example.chars().count())
            .max()
            .unwrap_or(0);
        for (example, what) in examples {
            text.push_str(&format!("  {example:<width$}   {what}\n"));
        }
        text.push('\n');
    }
    text.push_str(&format!("{}  {{usage}}\n\n{{all-args}}", m.help_usage()));
    text
}

/// Explains a command line `clap` refused, in the language of the person.
/// `clap` only speaks English, so the common cases are said again here;
/// the rare ones keep its own first line.
pub fn explain(m: &Messages, error: &clap::Error) -> Vec<Line> {
    let find = |wanted: ContextKind| {
        error.context().find_map(|(kind, value)| match value {
            ContextValue::String(text) if kind == wanted => Some(text.clone()),
            ContextValue::Strings(texts) if kind == wanted => Some(texts.join(", ")),
            _ => None,
        })
    };
    let argument = find(ContextKind::InvalidArg).unwrap_or_default();

    let mut lines = Vec::new();
    let title = match error.kind() {
        ErrorKind::UnknownArgument => m.usage_unknown_option(&argument),
        ErrorKind::MissingRequiredArgument => m.usage_missing(&argument),
        ErrorKind::InvalidValue | ErrorKind::ValueValidation => m.usage_bad_value(
            &argument,
            &find(ContextKind::InvalidValue).unwrap_or_default(),
        ),
        ErrorKind::ArgumentConflict => {
            m.usage_conflict(&argument, &find(ContextKind::PriorArg).unwrap_or_default())
        }
        _ => first_line(&error.to_string()),
    };
    lines.push(Line::fail().strong(title));
    if let Some(values) = find(ContextKind::ValidValue) {
        lines.push(Line::more().dim(m.usage_valid_values()).text(values));
    }
    if let Some(close) = find(ContextKind::SuggestedArg) {
        lines.push(Line::more().dim(m.usage_did_you_mean()).text(close));
    }
    lines.push(Line::more().dim(m.usage_see_help()).text("chjave --help"));
    lines
}

/// "error: something" without its "error: ".
fn first_line(text: &str) -> String {
    let line = text.lines().next().unwrap_or_default();
    line.strip_prefix("error: ").unwrap_or(line).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Lang;
    use clap::FromArgMatches;

    fn parse(arguments: &[&str]) -> Result<Cli, clap::Error> {
        let m = Messages::new(Lang::En);
        let matches = command(&m, String::new()).try_get_matches_from(arguments)?;
        Cli::from_arg_matches(&matches)
    }

    #[test]
    fn the_definition_is_coherent() {
        command(&Messages::new(Lang::En), String::new()).debug_assert();
    }

    #[test]
    fn every_command_and_option_is_explained_in_both_languages() {
        for lang in [Lang::En, Lang::Fr] {
            let m = Messages::new(lang);
            let mut root = command(&m, String::new());
            root.build();
            let commands = root
                .get_subcommands()
                .flat_map(|sub| std::iter::once(sub).chain(sub.get_subcommands()));
            for sub in commands {
                let name = sub.get_name();
                assert!(
                    sub.get_about()
                        .is_some_and(|about| !about.to_string().is_empty()),
                    "{lang:?}: {name} has no description"
                );
                for arg in sub.get_arguments() {
                    assert!(
                        arg.get_help()
                            .is_some_and(|help| !help.to_string().is_empty()),
                        "{lang:?}: {name} {} has no description",
                        arg.get_id()
                    );
                }
            }
        }
    }

    #[test]
    fn no_argument_means_the_selector() {
        let cli = parse(&["chjave"]).unwrap();
        assert!(cli.command.is_none() && cli.query.is_empty());
    }

    #[test]
    fn unknown_words_filter_the_selector() {
        let cli = parse(&["chjave", "git", "hub"]).unwrap();
        assert!(cli.command.is_none());
        assert_eq!(cli.query, ["git", "hub"]);
    }

    #[test]
    fn reads_show_with_its_options() {
        let cli = parse(&["chjave", "show", "mindlet/github", "--field", "username"]).unwrap();
        let Some(Command::Show(args)) = cli.command else {
            panic!("not show");
        };
        assert_eq!(args.path, "mindlet/github");
        assert_eq!(args.field, Some(Field::Username));
        assert!(!args.reveal && !args.clip);
    }

    #[test]
    fn global_options_work_after_the_command() {
        let cli = parse(&["chjave", "ls", "--json", "--no-color"]).unwrap();
        assert!(cli.json && cli.no_color);
    }

    #[test]
    fn a_pin_has_six_digits_unless_told_otherwise() {
        let cli = parse(&["chjave", "gen", "--pin"]).unwrap();
        let Some(Command::Gen(args)) = cli.command else {
            panic!("not gen");
        };
        assert_eq!(args.recipe.pin, Some(6));
        assert!(parse(&["chjave", "gen", "--pin", "4", "--length", "8"]).is_err());
    }

    #[test]
    fn a_wrong_field_is_explained_in_french() {
        let error = parse(&["chjave", "show", "x", "--field", "nope"]).unwrap_err();
        let lines = explain(&Messages::new(Lang::Fr), &error);
        let text: Vec<String> = lines.iter().map(Line::plain).collect();
        assert!(text[0].contains("nope"), "{text:?}");
        assert!(
            text[1].contains("password, username, url, otp, notes, env, expires"),
            "{text:?}"
        );
    }

    #[test]
    fn run_keeps_the_options_of_the_program() {
        let cli = parse(&[
            "chjave",
            "run",
            "--with",
            "mindlet/dev",
            "--",
            "npm",
            "run",
            "dev",
            "--json",
        ])
        .unwrap();
        let Some(Command::Run(args)) = cli.command else {
            panic!("not run");
        };
        assert_eq!(args.source.with, ["mindlet/dev"]);
        assert_eq!(args.command, ["npm", "run", "dev", "--json"]);
        assert!(!cli.json);
        // Without `--`, the program starts at the first word that is not an option.
        let cli = parse(&["chjave", "run", "node", "-e", "1"]).unwrap();
        let Some(Command::Run(args)) = cli.command else {
            panic!("not run");
        };
        assert_eq!(args.command, ["node", "-e", "1"]);
        assert!(parse(&["chjave", "run"]).is_err());
    }
}
