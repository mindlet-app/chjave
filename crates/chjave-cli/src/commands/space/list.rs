//! `chjave space`: every shared folder, how it stands, who is at its door.
//!
//! No network: what is shown is what the last sync brought.

use chjave_core::dev::quote;
use chjave_core::gpg::{Gpg, Key};
use chjave_core::keys::KnownKeys;
use chjave_core::share::{Door, Request, door};
use serde::Serialize;

use super::state::{self, StateJson};
use crate::commands::share::spoken;
use crate::context::Ctx;
use crate::exit::{Exit, Outcome};
use crate::style::{Line, clean};

#[derive(Serialize)]
struct SpaceJson {
    #[serde(flatten)]
    state: StateJson,
    /// Those who joined and ask to read.
    requests: Vec<KeyJson>,
    /// Those who read already, whose key is to be checked here.
    to_check: Vec<KeyJson>,
    /// Your key, when you are the one who waits.
    waiting: Option<KeyJson>,
}

#[derive(Serialize)]
struct KeyJson {
    name: String,
    email: String,
    fingerprint: String,
}

impl KeyJson {
    fn of(key: &Key) -> Self {
        Self {
            name: key.name().to_string(),
            email: key.email().unwrap_or_default().to_string(),
            fingerprint: key.fingerprint.clone(),
        }
    }

    fn list(requests: &[Request]) -> Vec<Self> {
        requests
            .iter()
            .map(|request| Self::of(&request.key))
            .collect()
    }
}

pub fn run(ctx: &Ctx) -> Outcome {
    let m = &ctx.m;
    let store = ctx.store()?;
    let states = state::all(&store)?;
    let known = KnownKeys::from(&Gpg::find()?);
    let doors: Vec<Door> = states
        .iter()
        .map(|state| match state.folder.as_str() {
            // The store itself has no door: nobody joins it.
            "" => Ok(Door::default()),
            folder => door(&store, &known, folder),
        })
        .collect::<Result<_, _>>()?;

    if ctx.json {
        let list: Vec<SpaceJson> = states
            .iter()
            .zip(&doors)
            .map(|(state, door)| SpaceJson {
                state: StateJson::of(ctx, state),
                requests: KeyJson::list(&door.requests),
                to_check: KeyJson::list(&door.to_check),
                waiting: door.yours_waiting.as_ref().map(KeyJson::of),
            })
            .collect();
        ctx.print_json(&list);
        return Ok(Exit::Ok);
    }
    if states.len() == 1 {
        ctx.err.line(Line::mark("·").text(m.space_none()));
        for (what, command) in [
            (m.space_to_share_one(), "chjave space share clients"),
            (m.space_to_join_one(), "chjave space join"),
        ] {
            ctx.err.line(Line::more().dim(what).text(command));
        }
        return Ok(Exit::Ok);
    }
    for line in state::lines(ctx, &states) {
        ctx.out.line(line);
    }
    for (state, door) in states.iter().zip(&doors) {
        let folder = state.folder.as_str();
        for line in at_the_door(ctx, folder, door) {
            ctx.out.line(line);
        }
    }
    Ok(Exit::Ok)
}

/// What a space waits for: somebody to be let in, a key to be checked, or
/// you.
pub fn at_the_door(ctx: &Ctx, folder: &str, door: &Door) -> Vec<Line> {
    let m = &ctx.m;
    let mut lines = Vec::new();
    let accept = format!("chjave space accept {}", quote(folder));
    for request in &door.requests {
        let name = clean(request.key.name());
        lines.extend([
            Line::new(),
            Line::warn().strong(m.space_asks_to_read(&name, folder)),
            Line::more().dim(m.space_call_then()).text(accept.as_str()),
        ]);
    }
    if let Some(key) = &door.yours_waiting {
        lines.push(Line::new());
        lines.extend(waiting(ctx, folder, key));
    } else {
        // Whoever only sees the names has nothing to write yet.
        for request in &door.to_check {
            let name = clean(request.key.name());
            lines.extend([
                Line::new(),
                Line::warn().text(m.space_key_to_check(&name, folder)),
                Line::more().dim(m.space_call_then()).text(accept.as_str()),
            ]);
        }
    }
    lines
}

/// What to do when you see the names and not the secrets yet.
pub fn waiting(ctx: &Ctx, folder: &str, key: &Key) -> Vec<Line> {
    let m = &ctx.m;
    vec![
        Line::warn().text(m.space_waiting(folder)),
        Line::more().text(m.space_read_yours()),
        Line::more().strong(spoken(key)),
    ]
}
