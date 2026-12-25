//! `chjave share clients --revoke camille`: one person less.
//!
//! Honest about what it does: what is written next is closed to them, what
//! they could read is not taken back. Their key still opens the old
//! versions the repository keeps. So the passwords to change are listed,
//! before the question and in the history.

use chjave_core::dev::quote;
use chjave_core::gpg::Gpg;
use chjave_core::share::{self, Person};
use chjave_core::store::Store;
use serde::Serialize;

use super::{Place, ShareArgs, folder_name, remote, word};
use crate::commands::sync::send_after_change;
use crate::commands::{DOT, question};
use crate::context::Ctx;
use crate::exit::{Exit, Failure, Outcome};
use crate::readers::name;
use crate::style::Line;

#[derive(Serialize)]
struct Report<'a> {
    folder: &'a str,
    removed: String,
    recipient: &'a str,
    /// The passwords the person could read: change them on their sites.
    to_change: &'a [String],
    encrypted_again: usize,
    sent: bool,
}

pub fn run(
    ctx: &Ctx,
    store: &Store,
    gpg: &Gpg,
    place: &Place,
    wanted: &str,
    args: &ShareArgs,
) -> Outcome {
    let m = &ctx.m;
    let folder = folder_name(ctx, &place.folder);
    let person = find(ctx, place, wanted, &folder)?;
    let is_last_own_key = person.is_mine
        && !place
            .sharing
            .people
            .iter()
            .any(|other| other.is_mine && other.recipient != person.recipient);
    if is_last_own_key {
        // Said before the question: the answer could only be no.
        return Err(chjave_core::Error::LastOwnKey.into());
    }
    let who = name(person);

    ctx.err
        .line(Line::warn().strong(m.revoke_keeps_what_was_read(&who)));
    ctx.err.line(Line::more().text(m.revoke_old_versions(&who)));
    if !place.has_own_list() {
        let above = folder_name(ctx, &place.sharing.decided_by);
        ctx.err
            .line(Line::more().dim(m.share_own_list(&folder, &above)));
    }
    for apart in &place.apart {
        ctx.err.line(Line::more().dim(m.share_apart(apart)));
    }
    if !place.entries.is_empty() {
        ctx.err.blank();
        ctx.err
            .line(Line::more().text(m.revoke_to_change(place.entries.len())));
        ctx.err.blank();
        for entry in &place.entries {
            ctx.err.line(Line::more().strong(format!("  {entry}")));
        }
    }
    if !question::confirm(ctx, &m.revoke_question(&who, &folder), args.yes)? {
        return Ok(Exit::Error);
    }

    let encrypting = m.share_encrypting(place.entries.len());
    let count = super::while_waiting(ctx, &encrypting, || {
        share::remove(store, gpg, &place.folder, &person.recipient, &place.entries)
    })?;
    let sending = send_after_change(ctx, store);
    if ctx.json {
        ctx.print_json(&Report {
            folder: word(&place.folder),
            removed: person.name(),
            recipient: &person.recipient,
            to_change: &place.entries,
            encrypted_again: count,
            sent: sending.sent,
        });
    } else if !ctx.out.is_terminal() {
        // The list of what is left to do is the result.
        for entry in &place.entries {
            ctx.out.raw(entry);
        }
    }
    let mut details = format!("{DOT}{}", m.revoke_encrypted_again(count));
    if sending.sent {
        details.push_str(&format!("{DOT}{}", m.word_sent()));
    }
    ctx.err.blank();
    ctx.err
        .line(Line::ok().strong(m.revoke_done(&who, &folder)).dim(details));
    if let Some(entry) = place.entries.first() {
        ctx.err.line(
            Line::more()
                .dim(m.revoke_now_change())
                .text(format!("chjave edit {}", quote(entry))),
        );
    }
    if let Some(remote) = remote(store, &place.folder) {
        ctx.err
            .line(Line::more().dim(m.revoke_repository(&who, &remote)));
    }
    if let Some(warning) = sending.warning {
        ctx.err.line(warning);
    }
    Ok(Exit::Ok)
}

/// The person `wanted` means: a name, an address, a key. Someone is taken
/// off only when there is no doubt who.
fn find<'a>(
    ctx: &Ctx,
    place: &'a Place,
    wanted: &str,
    folder: &str,
) -> Result<&'a Person, Failure> {
    let found = matching(&place.sharing.people, wanted);
    match found.as_slice() {
        [person] => Ok(person),
        _ => Err(Failure::Message {
            text: if found.is_empty() {
                ctx.m.revoke_nobody(wanted, folder)
            } else {
                ctx.m.revoke_several(wanted, found.len())
            },
            detail: Some(
                place
                    .sharing
                    .people
                    .iter()
                    .map(|person| format!("{} ({})", name(person), person.recipient))
                    .collect::<Vec<_>>()
                    .join("\n    "),
            ),
            exit: if found.is_empty() {
                Exit::NotFound
            } else {
                Exit::Usage
            },
        }),
    }
}

/// Those who are exactly `wanted`, else those whose name holds it.
fn matching<'a>(people: &'a [Person], wanted: &str) -> Vec<&'a Person> {
    let folded = wanted.trim().to_lowercase();
    if folded.is_empty() {
        return Vec::new();
    }
    let id: String = folded.split_whitespace().collect();
    let is_exactly = |person: &&Person| {
        person.recipient.to_lowercase() == folded
            || person.name().to_lowercase() == folded
            || person.key.as_ref().is_some_and(|key| {
                key.email()
                    .is_some_and(|email| email.to_lowercase() == folded)
                    || (id.len() >= 8 && key.fingerprint.to_lowercase().ends_with(&id))
            })
    };
    let exact: Vec<&Person> = people.iter().filter(is_exactly).collect();
    if !exact.is_empty() {
        return exact;
    }
    people
        .iter()
        .filter(|person| person.name().to_lowercase().contains(&folded))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chjave_core::gpg::Key;

    fn person(fingerprint: &str, user_id: &str) -> Person {
        Person {
            recipient: fingerprint.to_string(),
            key: Some(Key {
                fingerprint: fingerprint.to_string(),
                user_id: user_id.to_string(),
                created: None,
                expires: None,
                algorithm: String::new(),
            }),
            is_mine: false,
        }
    }

    #[test]
    fn someone_is_found_by_name_address_or_key() {
        let people = [
            person("AAAA1111BBBB2222", "Camille Rossi <camille@example.com>"),
            person("CCCC3333DDDD4444", "Nour Rossi <nour@example.com>"),
        ];
        let found = |wanted| {
            matching(&people, wanted)
                .iter()
                .map(|person| person.name())
                .collect::<Vec<_>>()
        };
        for wanted in [
            "camille",
            "Camille Rossi",
            "CAMILLE@example.com",
            "bbbb 2222",
        ] {
            assert_eq!(found(wanted), ["Camille Rossi"], "{wanted}");
        }
        assert_eq!(found("rossi").len(), 2);
        assert!(found("ada").is_empty() && found(" ").is_empty());
    }
}
