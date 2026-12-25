//! `chjave share --export-key me.asc`: your public key, for whoever shares
//! a folder with you. It opens nothing. It works before there is a store:
//! that is when somebody joining one needs it.

use std::path::Path;

use chjave_core::Error;
use chjave_core::gpg::{Gpg, Key};
use chjave_core::keys::KnownKeys;
use chjave_core::share::sharing;
use chjave_core::store::Store;
use serde::Serialize;

use super::spoken;
use crate::context::{Ctx, quoted_path, tilde};
use crate::exit::{Exit, Failure, Outcome};
use crate::style::Line;

#[derive(Serialize)]
struct Report<'a> {
    file: String,
    name: &'a str,
    email: &'a str,
    fingerprint: &'a str,
}

pub fn run(ctx: &Ctx, file: &Path, wanted: Option<&str>) -> Outcome {
    let m = &ctx.m;
    let gpg = Gpg::find()?;
    let key = own_key(ctx, &gpg, file, wanted)?;
    if file.exists() {
        // Perhaps the key of somebody else: never written over.
        return Err(Failure::message(m.export_exists(&tilde(file))));
    }
    gpg.export_public_key(&key.fingerprint, file)?;
    if ctx.json {
        ctx.print_json(&Report {
            file: file.display().to_string(),
            name: key.name(),
            email: key.email(),
            fingerprint: &key.fingerprint,
        });
        return Ok(Exit::Ok);
    }
    ctx.err.line(Line::ok().strong(m.export_done(&tilde(file))));
    ctx.err.blank();
    ctx.err.line(Line::more().strong(key.name()));
    ctx.err.line(Line::more().strong(spoken(&key.fingerprint)));
    ctx.err.blank();
    ctx.err.line(Line::more().text(m.export_send_it()));
    ctx.err
        .line(Line::more().text(m.export_read_aloud(key.fingerprint.len())));
    Ok(Exit::Ok)
}

/// The key to give: the one asked for, else the one the store uses, else
/// the only one there is.
fn own_key(ctx: &Ctx, gpg: &Gpg, file: &Path, wanted: Option<&str>) -> Result<Key, Failure> {
    let mut keys = gpg.secret_keys()?;
    if keys.is_empty() {
        return Err(Error::NoKeyFound.into());
    }
    if let Some(wanted) = wanted {
        let folded = wanted.split_whitespace().collect::<String>().to_uppercase();
        keys.retain(|key| {
            (folded.len() >= 8 && key.fingerprint.ends_with(folded.trim_start_matches("0X")))
                || key.email().eq_ignore_ascii_case(wanted.trim())
        });
    } else if keys.len() > 1 {
        let used: Vec<String> = Store::open(Store::default_root())
            .and_then(|store| sharing(&store, &KnownKeys::from(gpg), ""))
            .map(|sharing| sharing.people)
            .unwrap_or_default()
            .into_iter()
            .filter(|person| person.is_mine)
            .filter_map(|person| person.key.map(|key| key.fingerprint))
            .collect();
        if keys.iter().any(|key| used.contains(&key.fingerprint)) {
            keys.retain(|key| used.contains(&key.fingerprint));
        }
    }
    match keys.len() {
        1 => Ok(keys.remove(0)),
        0 => Err(Error::KeyMissing {
            key: wanted.unwrap_or_default().to_string(),
        }
        .into()),
        count => Err(Failure::Message {
            text: ctx.m.export_several(count),
            detail: Some(
                keys.iter()
                    .map(|key| {
                        format!(
                            "chjave share --export-key {} --key {}",
                            quoted_path(file),
                            key.fingerprint
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n    "),
            ),
            exit: Exit::Usage,
        }),
    }
}
