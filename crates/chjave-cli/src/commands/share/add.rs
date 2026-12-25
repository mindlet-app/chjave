//! `chjave share clients --with camille.asc`: one more person.
//!
//! The one thing that can go wrong is the key: a file that came by message
//! may hold the key of somebody else under the right name. What proves it
//! is its owner reading the fingerprint aloud. So it is shown whole, and
//! the question asked is whether that was done, not whether to go on. A
//! script cannot answer it with `--yes`: it gives the fingerprint it was
//! told.
//!
//! `chjave space accept` comes here too ([`add`]): the key is then the one
//! the person left in the shared folder, and it proves no more than a file.

use std::fs;
use std::path::Path;

use chjave_core::dev::quote;
use chjave_core::gpg::{Gpg, Key};
use chjave_core::share;
use chjave_core::store::Store;
use serde::Serialize;

use super::{Place, ShareArgs, folder_name, remote, spoken, word};
use crate::commands::sync::send_after_change;
use crate::commands::{DOT, question};
use crate::context::{Ctx, tilde};
use crate::exit::{Exit, Failure, Outcome};
use crate::style::{Line, is_hidden, pad_right};

const LABELS: usize = 15;

#[derive(Serialize)]
struct Report<'a> {
    folder: &'a str,
    added: &'a str,
    fingerprint: &'a str,
    /// False when the person was already in the list, and only their key
    /// was missing here.
    is_new: bool,
    encrypted_again: usize,
    sent: bool,
}

/// A public key somebody gave.
pub struct Offer<'a> {
    pub data: &'a [u8],
    /// Where it was found, as it is said.
    pub origin: &'a str,
    /// The person already has the files: they left the key there.
    pub has_repository: bool,
}

/// What was typed to answer in advance.
pub struct Answers<'a> {
    pub fingerprint: Option<&'a str>,
    pub yes: bool,
}

pub fn run(
    ctx: &Ctx,
    store: &Store,
    gpg: &Gpg,
    place: &Place,
    file: &Path,
    args: &ShareArgs,
) -> Outcome {
    let data = fs::read(file).map_err(|error| Failure::Message {
        text: ctx.m.share_file_unreadable(&tilde(file)),
        detail: Some(error.to_string()),
        exit: Exit::Usage,
    })?;
    let offer = Offer {
        data: &data,
        origin: &tilde(file),
        has_repository: false,
    };
    let answers = Answers {
        fingerprint: args.fingerprint.as_deref(),
        yes: args.yes,
    };
    add(ctx, store, gpg, place, &offer, &answers)
}

/// Lets the owner of a key read a folder, once its fingerprint is checked.
pub fn add(
    ctx: &Ctx,
    store: &Store,
    gpg: &Gpg,
    place: &Place,
    offer: &Offer,
    answers: &Answers,
) -> Outcome {
    let m = &ctx.m;
    let key = read_key(ctx, gpg, offer)?;
    let name = key.name();
    let folder = folder_name(ctx, &place.folder);

    let listed = place.sharing.people.iter().find(|person| {
        // Without their key here, the list only gives an identifier.
        person.key.as_ref().map_or_else(
            || names_the_key(&person.recipient, &key),
            |known| known.fingerprint == key.fingerprint,
        )
    });
    if let Some(person) = listed
        && person.key.is_some()
        && (person.is_mine || person.certified.is_some())
    {
        ctx.err
            .line(Line::mark("·").text(m.share_already_there(name, &folder)));
        if ctx.json {
            report(ctx, place, &key, false, 0, false);
        }
        return Ok(Exit::Ok);
    }

    show_key(ctx, &key, offer);
    let is_doubled = place.sharing.people.iter().any(|person| {
        person.key.as_ref().is_some_and(|known| {
            known.fingerprint != key.fingerprint
                && !key.email().is_empty()
                && known.email().eq_ignore_ascii_case(key.email())
        })
    });
    if is_doubled {
        ctx.err.blank();
        ctx.err
            .line(Line::warn().strong(m.share_other_key(name, &folder)));
    }
    check_fingerprint(ctx, &key, answers.fingerprint)?;

    if listed.is_none() {
        show_effect(ctx, store, place, &key, &folder);
        if !question::confirm(ctx, &m.share_question(&folder, name), answers.yes)? {
            return Ok(Exit::Error);
        }
    }
    let encrypted = m.share_encrypting(place.entries.len());
    let count = super::while_waiting(ctx, &encrypted, || {
        share::add(store, gpg, &place.folder, offer.data, &key.fingerprint)
    })?;
    let is_new = listed.is_none();
    let sending = send_after_change(ctx, store);
    if ctx.json {
        report(ctx, place, &key, is_new, count, sending.sent);
    }

    if !answers.yes {
        ctx.err.blank();
    }
    if is_new {
        let people = m.for_people(place.sharing.people.len() + 1);
        let mut details = format!("{DOT}{}{DOT}{people}", m.entries(count));
        if sending.sent {
            details.push_str(&format!("{DOT}{}", m.word_sent()));
        }
        ctx.err
            .line(Line::ok().strong(m.share_done(&folder, name)).dim(details));
        if !offer.has_repository
            && let Some(remote) = remote(store, &place.folder)
        {
            // The key opens the files; somebody still has to give them.
            ctx.err
                .line(Line::more().dim(m.share_needs_repository(name, &remote)));
        }
    } else {
        ctx.err
            .line(Line::ok().strong(m.share_key_learned(name, &folder)));
    }
    if let Some(warning) = sending.warning {
        ctx.err.line(warning);
    }
    Ok(Exit::Ok)
}

fn report(ctx: &Ctx, place: &Place, key: &Key, is_new: bool, count: usize, sent: bool) {
    ctx.print_json(&Report {
        folder: word(&place.folder),
        added: key.name(),
        fingerprint: &key.fingerprint,
        is_new,
        encrypted_again: count,
        sent,
    });
}

/// The one public key of the file, if it can be used at all.
fn read_key(ctx: &Ctx, gpg: &Gpg, offer: &Offer) -> Result<Key, Failure> {
    let m = &ctx.m;
    let data = offer.data;
    let refuse = |text: String, detail: &str| Failure::Message {
        text,
        detail: Some(detail.to_string()),
        exit: Exit::Key,
    };
    if holds_private_key(data) {
        return Err(refuse(m.share_private_key(), m.share_private_key_why()));
    }
    let mut keys = gpg
        .read_keys(data)
        .map_err(|_| refuse(m.share_no_key_in(offer.origin), m.share_how_to_get_a_key()))?;
    if keys.len() > 1 {
        // Which one was read aloud? And the others would come along.
        return Err(refuse(m.share_several_keys(keys.len()), m.share_one_key()));
    }
    let key = keys.remove(0);
    if key.user_id.chars().any(is_hidden) {
        // Made to look like something else on a screen.
        return Err(refuse(m.share_strange_name(), m.share_strange_name_why()));
    }
    if key.expires.is_some_and(|date| date <= ctx.clock.now()) {
        return Err(refuse(
            m.share_key_expired(key.name()),
            m.share_key_expired_why(),
        ));
    }
    Ok(key)
}

/// True when the file holds a private key: exporting the wrong half is an
/// easy mistake, and importing it would only spread it further.
fn holds_private_key(data: &[u8]) -> bool {
    const MARK: &[u8] = b"PRIVATE KEY BLOCK";
    if data.windows(MARK.len()).any(|window| window == MARK) {
        return true;
    }
    // Without its text armour, a key starts with the kind of its first
    // packet: 5 is a private key.
    data.first().is_some_and(|first| {
        let kind = if first & 0x40 != 0 {
            first & 0x3f
        } else {
            (first >> 2) & 0x0f
        };
        first & 0x80 != 0 && kind == 5
    })
}

/// True when `recipient`, a line of a `.gpg-id`, means this key: its
/// fingerprint, the end of it, or its address.
fn names_the_key(recipient: &str, key: &Key) -> bool {
    let id = recipient.trim_start_matches("0x").to_uppercase();
    (id.len() >= 8 && key.fingerprint.ends_with(&id))
        || (!key.email().is_empty() && recipient.eq_ignore_ascii_case(key.email()))
}

fn show_key(ctx: &Ctx, key: &Key, offer: &Offer) {
    let m = &ctx.m;
    ctx.err.line(Line::new().text(m.share_key_in(offer.origin)));
    ctx.err.blank();
    let mut line = Line::more().strong(key.name());
    if !key.email().is_empty() && key.email() != key.name() {
        line = line.dim(format!(" <{}>", key.email()));
    }
    ctx.err.line(line);
    ctx.err.line(Line::more().strong(spoken(&key.fingerprint)));
    ctx.err.blank();
    ctx.err
        .line(Line::more().text(m.share_read_it_aloud(key.name(), key.fingerprint.len())));
    ctx.err
        .line(Line::more().dim(m.share_why_aloud(offer.has_repository)));
}

/// Goes on only when the fingerprint was compared: by the person at the
/// keyboard, or with the one a script was given.
fn check_fingerprint(ctx: &Ctx, key: &Key, told: Option<&str>) -> Result<(), Failure> {
    let m = &ctx.m;
    if let Some(told) = told {
        let told = plain(told);
        if told == key.fingerprint {
            return Ok(());
        }
        // A short identifier can be imitated: only the whole counts.
        if key.fingerprint.ends_with(&told) {
            return Err(Failure::Usage(
                m.share_fingerprint_too_short(key.fingerprint.len()),
            ));
        }
        return Err(Failure::Message {
            text: m.share_fingerprint_differs(key.name()),
            detail: Some(m.share_fingerprint_differs_why().to_string()),
            exit: Exit::Key,
        });
    }
    if !ctx.can_ask() {
        return Err(Failure::Usage(m.share_give_the_fingerprint()));
    }
    ctx.err.blank();
    let question = m.share_was_it_read(key.name(), key.fingerprint.len());
    if question::ask_yes(ctx, &question, false)? {
        return Ok(());
    }
    ctx.err
        .line(Line::new().dim(m.share_call_first(key.name())));
    Err(Failure::Quiet(Exit::Error))
}

/// A fingerprint as it was typed, without the gaps it is read with.
pub fn plain(fingerprint: &str) -> String {
    fingerprint
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_uppercase()
}

/// What the person will read, and what they will not.
fn show_effect(ctx: &Ctx, store: &Store, place: &Place, key: &Key, folder: &str) {
    let m = &ctx.m;
    let row = |label: &str| Line::more().dim(pad_right(label, LABELS));
    let before = place.names();
    let mut after = before.clone();
    after.push(key.name().to_string());
    ctx.err.blank();
    ctx.err.line(
        row(m.label_folder())
            .strong(folder)
            .dim(format!("{DOT}{}", m.entries(place.entries.len()))),
    );
    ctx.err.line(
        row(m.label_readers())
            .text(before.join(", "))
            .dim("  →  ")
            .strong(after.join(", ")),
    );
    ctx.err.blank();
    ctx.err.line(Line::more().text(m.share_what_they_read(
        key.name(),
        folder,
        place.entries.len(),
    )));
    for apart in &place.apart {
        ctx.err.line(Line::more().dim(m.share_apart(apart)));
    }
    if !place.has_own_list() {
        let above = folder_name(ctx, &place.sharing.decided_by);
        ctx.err
            .line(Line::more().dim(m.share_own_list(folder, &above)));
    }
    // The repository of a space holds that folder and nothing else.
    let is_whole = store
        .space_of(&place.folder)
        .is_ok_and(|space| space.folder == place.folder);
    if !is_whole && remote(store, &place.folder).is_some() {
        ctx.err.line(Line::more().dim(m.share_names_are_visible()));
        ctx.err.line(
            Line::more()
                .dim(m.share_only_this_folder())
                .text(format!("chjave space share {}", quote(&place.folder))),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key() -> Key {
        Key {
            fingerprint: "0123456789ABCDEF01234567A8283691723DCDD4".to_string(),
            user_id: "Camille Rossi <camille@example.com>".to_string(),
            created: None,
            expires: None,
            algorithm: String::new(),
        }
    }

    #[test]
    fn a_line_of_the_list_may_name_the_key_in_several_ways() {
        for recipient in [
            "0123456789ABCDEF01234567A8283691723DCDD4",
            "0xA8283691723DCDD4",
            "723dcdd4",
            "Camille@Example.com",
        ] {
            assert!(names_the_key(recipient, &key()), "{recipient}");
        }
        for recipient in ["CDD4", "ada@example.com", "A8283691723DCDD5"] {
            assert!(!names_the_key(recipient, &key()), "{recipient}");
        }
    }

    #[test]
    fn a_private_key_is_recognised() {
        assert!(holds_private_key(
            b"-----BEGIN PGP PRIVATE KEY BLOCK-----\n\nlQ=="
        ));
        assert!(!holds_private_key(
            b"-----BEGIN PGP PUBLIC KEY BLOCK-----\n\nmQ=="
        ));
        // Not armoured: old and new packets, private then public.
        assert!(holds_private_key(&[0x94, 0x58]) && holds_private_key(&[0xc5, 0x58]));
        assert!(!holds_private_key(&[0x98, 0x33]) && !holds_private_key(&[0xc6, 0x33]));
        assert!(!holds_private_key(b""));
    }
}
