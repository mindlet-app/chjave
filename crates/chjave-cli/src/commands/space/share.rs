//! `chjave space share clients --with nour`: gives a folder a repository of
//! its own, and invites somebody there. Like the window "Add a space" of
//! the app.
//!
//! What is said before: where it goes, who will see what. The repository is
//! made on GitHub first, because it is the step that can fail; the folder
//! only changes once it has somewhere to go. If anything stops halfway, the
//! same command goes on from there.

use chjave_core::Error;
use chjave_core::dev::quote;
use chjave_core::github::{GitHub, repository_of};
use chjave_core::gpg::Gpg;
use chjave_core::keys::KnownKeys;
use chjave_core::share;
use chjave_core::store::Store;
use serde::Serialize;

use super::{
    LABELS, ShareArgs, github, invite, is_folder_name, is_repository_name, login, unreachable,
};
use crate::commands::share::{Place, while_waiting};
use crate::commands::sync::send_after_change;
use crate::commands::{DOT, places, question};
use crate::context::Ctx;
use crate::errors;
use crate::exit::{Exit, Failure, Outcome};
use crate::history::remote_label;
use crate::style::{Line, pad_right};

#[derive(Serialize)]
struct Report<'a> {
    folder: &'a str,
    /// The address, for Git.
    remote: &'a str,
    /// "owner/name", when it is on GitHub.
    repository: Option<&'a str>,
    invited: Option<&'a str>,
    /// False when it was already a space, and only this was missing.
    is_new: bool,
    sent: bool,
}

/// Where the folder goes.
enum Target {
    /// A repository that exists, and is empty.
    Address(String),
    /// One to create on GitHub, private.
    New { owner: String, name: String },
}

impl Target {
    /// "owner/name", when it is on GitHub.
    fn repository(&self) -> Option<String> {
        match self {
            Target::Address(url) => repository_of(url),
            Target::New { owner, name } => Some(format!("{owner}/{name}")),
        }
    }
}

pub fn run(ctx: &Ctx, args: &ShareArgs) -> Outcome {
    let m = &ctx.m;
    let store = ctx.store()?;
    let gpg = Gpg::find()?;
    let folder = args.folder.trim_matches('/');
    let is_space = check_folder(ctx, &store, folder, &args.folder)?;
    let login = args
        .with
        .as_deref()
        .map(|typed| login(ctx, typed))
        .transpose()?;

    if is_space && let Some(url) = store.space_of(folder)?.repository.remote_url() {
        return already_there(ctx, &store, folder, &url, login.as_deref(), args);
    }

    // GitHub is asked for who we are, and nothing is created yet.
    let mut account = None;
    let target = if let Some(url) = &args.url {
        if login.is_some() {
            if repository_of(url).is_none() {
                return Err(Failure::Usage(m.space_with_needs_github()));
            }
            account = Some(github(ctx, "")?);
        }
        Target::Address(url.clone())
    } else {
        let (github, login) = github(ctx, m.space_or_give_an_address())?;
        let owner = args.owner.clone().unwrap_or_else(|| login.clone());
        let name = args.name.clone().unwrap_or_else(|| suggested(folder));
        for word in [&owner, &name] {
            if !is_repository_name(word) {
                return Err(Failure::Usage(m.space_bad_repository_name(word)));
            }
        }
        account = Some((github, login));
        Target::New { owner, name }
    };

    let place = Place::read(&store, &KnownKeys::from(&gpg), folder)?;
    let entries = places::entries_in(&store, folder)?.len();
    show_plan(ctx, folder, entries, &place, &target, login.as_deref());
    if args.owner.is_none()
        && !args.yes
        && let Some((github, account)) = &account
        && matches!(target, Target::New { .. })
    {
        show_other_owners(ctx, github, account);
    }
    if !question::confirm(ctx, &m.space_share_question(folder), args.yes)? {
        return Ok(Exit::Error);
    }

    let github = account.map(|(github, _)| github);
    let repository = target.repository();
    let shared = while_waiting(ctx, m.space_sharing(), || {
        make(&store, &gpg, folder, is_space, &target, github.as_ref())
    });
    let address = match shared {
        Ok(address) => address,
        Err(error) => return Err(go_on_later(ctx, &store, folder, &target, error)),
    };
    let sending = send_after_change(ctx, &store);
    if let (Some(github), Some(login), Some(repository)) = (&github, &login, &repository)
        && let Err(failure) = invite::send(ctx, github, repository, login)
    {
        // The folder is shared: only the invitation is missing.
        ctx.err.blank();
        ctx.err
            .line(Line::ok().strong(m.space_shared(folder, &remote_label(&address))));
        errors::report(ctx, "space", &failure);
        return Err(Failure::Quiet(failure.exit()));
    }

    if ctx.json {
        ctx.print_json(&Report {
            folder,
            remote: &address,
            repository: repository.as_deref(),
            invited: login.as_deref(),
            is_new: !is_space,
            sent: sending.warning.is_none(),
        });
    }
    if !args.yes {
        ctx.err.blank();
    }
    let invited = login
        .as_deref()
        .map(|login| format!("{DOT}{}", m.space_one_invited(login)))
        .unwrap_or_default();
    ctx.err.line(
        Line::ok()
            .strong(m.space_shared(folder, &remote_label(&address)))
            .dim(invited),
    );
    let join = repository.clone().unwrap_or_else(|| address.clone());
    if login.is_some() {
        for line in invite::what_next(ctx, folder, &join) {
            ctx.err.line(line);
        }
    } else if repository.is_some() {
        ctx.err.line(
            Line::more()
                .dim(m.space_to_invite())
                .text(format!("chjave space invite {} LOGIN", quote(folder))),
        );
    } else {
        ctx.err.line(
            Line::more()
                .dim(m.space_give_access_there())
                .text(format!("chjave space join {}", quote(&join))),
        );
    }
    if let Some(warning) = sending.warning {
        ctx.err.line(warning);
    }
    Ok(Exit::Ok)
}

/// Refuses what cannot be a space. True when it is one already.
fn check_folder(ctx: &Ctx, store: &Store, folder: &str, typed: &str) -> Result<bool, Failure> {
    let m = &ctx.m;
    if folder.is_empty() {
        return Err(Failure::Usage(m.space_not_the_whole_store()));
    }
    if !is_folder_name(folder) {
        return Err(Error::InvalidName {
            path: typed.to_string(),
        }
        .into());
    }
    if store.contains(folder) && !places::is_folder(store, folder) {
        return Err(Failure::Usage(m.share_is_an_entry(folder)));
    }
    let spaces = store.space_folders()?;
    if spaces.iter().any(|space| space == folder) {
        return Ok(true);
    }
    super::refuse_overlap(&spaces, folder)?;
    Ok(false)
}

/// The folder has its repository: what is left is to invite somebody.
fn already_there(
    ctx: &Ctx,
    store: &Store,
    folder: &str,
    url: &str,
    login: Option<&str>,
    args: &ShareArgs,
) -> Outcome {
    let m = &ctx.m;
    let label = remote_label(url);
    let is_another = args.url.as_ref().is_some_and(|other| other != url)
        || args.name.is_some()
        || args.owner.is_some();
    if is_another {
        return Err(Failure::Usage(m.space_shared_elsewhere(folder, &label)));
    }
    if let Some(login) = login {
        return invite::invite(ctx, store, folder, login, args.yes);
    }
    if ctx.json {
        ctx.print_json(&Report {
            folder,
            remote: url,
            repository: repository_of(url).as_deref(),
            invited: None,
            is_new: false,
            sent: false,
        });
    }
    ctx.err
        .line(Line::mark("·").text(m.space_already_shared(folder, &label)));
    if repository_of(url).is_some() {
        ctx.err.line(
            Line::more()
                .dim(m.space_to_invite())
                .text(format!("chjave space invite {} LOGIN", quote(folder))),
        );
    }
    Ok(Exit::Ok)
}

/// The repository, then the folder, then the link between them. Every step
/// can be done again. Returns the address.
fn make(
    store: &Store,
    gpg: &Gpg,
    folder: &str,
    is_space: bool,
    target: &Target,
    github: Option<&GitHub>,
) -> chjave_core::Result<String> {
    let address = match (target, github) {
        (Target::New { owner, name }, Some(github)) => github.prepare_private(owner, name)?,
        (Target::New { owner, name }, None) => format!("https://github.com/{owner}/{name}.git"),
        (Target::Address(url), _) => url.clone(),
    };
    if !is_space {
        share::open_space(store, gpg, folder)?;
    }
    store.connect_space(folder, &address)?;
    Ok(address)
}

/// Says what stopped, what is already done, and that the same command goes
/// on from there.
fn go_on_later(ctx: &Ctx, store: &Store, folder: &str, target: &Target, error: Error) -> Failure {
    let m = &ctx.m;
    let address = match target {
        Target::Address(url) => url.as_str(),
        Target::New { .. } => "https://github.com/",
    };
    let is_taken = matches!(error, Error::RemoteNotEmpty);
    let failure = unreachable(ctx, error, address);
    errors::report(ctx, "space", &failure);
    if is_taken {
        ctx.err
            .line(Line::more().dim(m.space_choose_an_empty_one()));
    }
    let is_open = store
        .space_folders()
        .is_ok_and(|spaces| spaces.iter().any(|space| space == folder));
    if is_open {
        ctx.err
            .line(Line::more().dim(m.space_waits_for_its_repository(folder)));
    }
    if !is_taken {
        ctx.err.line(
            Line::more()
                .dim(m.space_to_go_on())
                .text(ctx.typed.as_str()),
        );
    }
    Failure::Quiet(failure.exit())
}

fn show_plan(
    ctx: &Ctx,
    folder: &str,
    entries: usize,
    place: &Place,
    target: &Target,
    login: Option<&str>,
) {
    let m = &ctx.m;
    let row = |label: &str| Line::more().dim(pad_right(label, LABELS));
    let count = match entries {
        0 => m.space_empty_for_now().to_string(),
        _ => m.entries(entries),
    };
    ctx.err.line(
        row(m.label_folder())
            .strong(folder)
            .dim(format!("{DOT}{count}")),
    );
    ctx.err.line(match target {
        Target::New { owner, name } => row(m.label_repository())
            .strong(format!("github.com/{owner}/{name}"))
            .dim(format!("{DOT}{}", m.space_private())),
        Target::Address(url) => row(m.label_repository()).strong(remote_label(url)),
    });
    if let Some(login) = login {
        ctx.err.line(row(m.label_invited()).strong(login));
    }
    ctx.err
        .line(row(m.label_readers()).text(place.names().join(", ")));
    ctx.err.blank();
    for line in m.space_what_it_does() {
        ctx.err.line(Line::more().text(line));
    }
    if let Some(login) = login {
        ctx.err
            .line(Line::more().text(m.space_what_they_see(login)));
    }
    let others = place.others();
    if !others.is_empty() {
        // The folder leaves the repository they have.
        ctx.err
            .line(Line::more().text(m.space_others_join_too(&others)));
    }
    if entries > 0 {
        ctx.err.line(Line::more().dim(m.space_starts_today()));
    }
}

/// An organization is often the right owner, and nobody thinks of it.
fn show_other_owners(ctx: &Ctx, github: &GitHub, account: &str) {
    let mut others = github.owners().unwrap_or_default();
    others.retain(|owner| owner != account);
    if !others.is_empty() {
        ctx.err.line(
            Line::more()
                .dim(ctx.m.space_other_owners())
                .text(format!("--owner {}", others.join(" | "))),
        );
    }
}

/// "pass-societe" for "travail/Société": a name GitHub accepts, the one the
/// app suggests too.
fn suggested(folder: &str) -> String {
    let name = folder.rsplit('/').next().unwrap_or(folder);
    let plain: String = name.to_lowercase().chars().map(without_accent).collect();
    let words: Vec<&str> = plain
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    if words.is_empty() {
        return String::new();
    }
    format!("pass-{}", words.join("-"))
}

/// The letter without its accent, for those of the languages around us. One
/// that is not known becomes a dash.
fn without_accent(letter: char) -> char {
    match letter {
        'à' | 'á' | 'â' | 'ä' | 'ã' | 'å' => 'a',
        'ç' => 'c',
        'è' | 'é' | 'ê' | 'ë' => 'e',
        'ì' | 'í' | 'î' | 'ï' => 'i',
        'ñ' => 'n',
        'ò' | 'ó' | 'ô' | 'ö' | 'õ' => 'o',
        'ù' | 'ú' | 'û' | 'ü' => 'u',
        'ý' | 'ÿ' => 'y',
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggests_a_name_github_accepts() {
        for (folder, name) in [
            ("clients", "pass-clients"),
            ("travail/Société Générale", "pass-societe-generale"),
            ("R&D (2026)", "pass-r-d-2026"),
        ] {
            assert_eq!(suggested(folder), name);
            assert!(is_repository_name(&suggested(folder)));
        }
        // Nothing GitHub could write: the person has to choose.
        assert!(!is_repository_name(&suggested("日本")));
    }
}
