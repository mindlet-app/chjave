//! The answer to the browser: which entries belong to this page, then the
//! one the person chose.
//!
//! A message is JSON after its length on four bytes, both ways. The browser
//! starts a process for each question, so this one reads a single message,
//! answers, and ends: it has no state to steal or to confuse.
//!
//! What this side guarantees, whatever the extension asks:
//!
//! - `match` and `search` give names. Nothing is decrypted: the address of
//!   an entry comes from its name or from what decrypting it once taught
//!   (`chjave_core::usage`).
//! - `fill` decrypts one entry, and gives only the fields the page has. The
//!   address is read again in the decrypted entry: when it is another site,
//!   the answer is no, and no question can change that. When the entry has
//!   no address, the answer is no until the person said they know.
//! - A page without HTTPS gets nothing at all.
//! - An error is a word from a fixed list, never a sentence of a tool.
//!   Nothing is written on stderr, which a browser may keep in a log.

use std::io::{self, Read, Write};
use std::process::ExitCode;

use chjave_core::Error;
use chjave_core::otp::Totp;
use chjave_core::search::search;
use chjave_core::site::{Address, Nearness, Page, Refused};
use chjave_core::store::{Entry, Store};
use chjave_core::usage::{Record, Usage};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use zeroize::Zeroizing;

use crate::context::{load_usage, now};

/// The version of these messages. It goes up when an old extension and a
/// new `chjave`, or the reverse, would misunderstand each other.
const PROTOCOL: u32 = 1;

/// The longest question. The browser would send up to 64 MB; ours hold an
/// origin and the name of an entry.
const MAX_QUESTION: usize = 8 * 1024;
/// The longest answer a browser accepts.
const MAX_ANSWER: usize = 1024 * 1024;
const MAX_PATH: usize = 1024;
const MAX_QUERY: usize = 200;
/// How many names are given at once.
const MAX_OFFERS: usize = 50;

/// What the extension can ask. A field too many, or missing, and the whole
/// message is refused.
#[derive(Debug, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case", deny_unknown_fields)]
enum Question {
    /// The entries of this site.
    Match { origin: String },
    /// The entries whose name looks like `query`, of any site.
    Search { origin: String, query: String },
    /// The fields of one entry, for this page.
    Fill {
        origin: String,
        path: String,
        fields: Vec<Field>,
        /// The person was told that the entry has no address, and wants it
        /// all the same.
        #[serde(default)]
        without_address: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Field {
    Username,
    Password,
    Otp,
}

/// Why there is no answer, as a word the extension translates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Problem {
    /// The message is not one of ours.
    BadQuestion,
    /// The extension speaks another version.
    Version,
    BadOrigin,
    Insecure,
    NoStore,
    NoEntry,
    /// The entry is for another site.
    OtherSite,
    /// Nothing says which site the entry is for.
    NoAddress,
    NoOtp,
    GpgMissing,
    KeyMissing,
    Locked,
    Failed,
}

impl From<Error> for Problem {
    fn from(error: Error) -> Self {
        match error {
            Error::StoreMissing { .. } | Error::StoreUnreadable { .. } => Problem::NoStore,
            Error::EntryNotFound { .. } | Error::InvalidName { .. } => Problem::NoEntry,
            Error::NoOtp | Error::InvalidOtp { .. } => Problem::NoOtp,
            Error::GpgMissing => Problem::GpgMissing,
            Error::KeyMissing { .. } => Problem::KeyMissing,
            Error::KeyLocked { .. } => Problem::Locked,
            _ => Problem::Failed,
        }
    }
}

impl From<Refused> for Problem {
    fn from(refused: Refused) -> Self {
        match refused {
            Refused::Malformed => Problem::BadOrigin,
            Refused::Insecure => Problem::Insecure,
        }
    }
}

/// A refusal, and the site of the entry when that is the reason.
#[derive(Debug, PartialEq, Eq)]
struct Refusal {
    problem: Problem,
    address: Option<String>,
}

impl<P: Into<Problem>> From<P> for Refusal {
    fn from(problem: P) -> Self {
        Self {
            problem: problem.into(),
            address: None,
        }
    }
}

/// Whether an entry belongs to the page, as far as one knows without
/// decrypting it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
enum Fit {
    Here,
    /// No address is known: it may be this site or another.
    Unknown,
    Elsewhere,
}

/// A name in the list of the extension.
#[derive(Debug, PartialEq, Eq, Serialize)]
struct Offer {
    path: String,
    fit: Fit,
    #[serde(skip_serializing_if = "Option::is_none")]
    address: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    otp: Option<bool>,
}

#[derive(Serialize)]
struct Offers {
    v: u32,
    ok: bool,
    host: String,
    entries: Vec<Offer>,
}

/// The only answer that holds a secret. It borrows it: the entry is wiped
/// from memory when it is dropped, after the answer is written.
#[derive(Serialize)]
struct Fields<'a> {
    v: u32,
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    username: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    password: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    otp: Option<&'a str>,
}

#[derive(Serialize)]
struct No {
    v: u32,
    ok: bool,
    error: Problem,
    #[serde(skip_serializing_if = "Option::is_none")]
    address: Option<String>,
}

/// An answer ready to send, wiped from memory once sent.
type Answer = Zeroizing<Vec<u8>>;

/// Answers the browser that started this program for `caller`.
pub fn run(caller: &str) -> ExitCode {
    // The text of a panic can quote the value it stumbled on.
    std::panic::set_hook(Box::new(|_| {}));
    if !super::is_allowed(caller) {
        return ExitCode::FAILURE;
    }
    let answer = match read_message(&mut io::stdin().lock()) {
        Ok(Some(message)) => answer(&message),
        // Closed before asking anything: nobody waits for an answer.
        Ok(None) => return ExitCode::SUCCESS,
        Err(refusal) => refuse(refusal),
    };
    match write_message(&mut io::stdout().lock(), &answer) {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}

/// Reads one message. None when the input ends before it starts.
fn read_message(input: &mut impl Read) -> Result<Option<Vec<u8>>, Refusal> {
    let bad = |_| Refusal::from(Problem::BadQuestion);
    let mut length = [0; 4];
    let started = input.read(&mut length).map_err(bad)?;
    if started == 0 {
        return Ok(None);
    }
    input.read_exact(&mut length[started..]).map_err(bad)?;
    let length = u32::from_ne_bytes(length) as usize;
    if length == 0 || length > MAX_QUESTION {
        return Err(Problem::BadQuestion.into());
    }
    let mut message = vec![0; length];
    input.read_exact(&mut message).map_err(bad)?;
    Ok(Some(message))
}

fn write_message(output: &mut impl Write, message: &[u8]) -> io::Result<()> {
    let length = u32::try_from(message.len()).map_err(io::Error::other)?;
    output.write_all(&length.to_ne_bytes())?;
    output.write_all(message)?;
    output.flush()
}

/// `value` as JSON. The room is taken at once, so that no half-written copy
/// of a secret stays behind in memory when the text grows.
fn json(value: &impl Serialize) -> Option<Answer> {
    let mut text = Zeroizing::new(Vec::with_capacity(MAX_ANSWER));
    serde_json::to_writer(&mut *text, value).ok()?;
    (text.len() <= MAX_ANSWER).then_some(text)
}

fn refuse(refusal: Refusal) -> Answer {
    json(&No {
        v: PROTOCOL,
        ok: false,
        error: refusal.problem,
        address: refusal.address,
    })
    .unwrap_or_default()
}

fn answer(message: &[u8]) -> Answer {
    understand(message)
        .and_then(|question| reply(&question))
        .unwrap_or_else(refuse)
}

fn understand(message: &[u8]) -> Result<Question, Refusal> {
    let mut message: Map<String, Value> =
        serde_json::from_slice(message).map_err(|_| Problem::BadQuestion)?;
    // The version is looked at first, alone: the rest may be what another
    // one says.
    match message.remove("v").as_ref().and_then(Value::as_u64) {
        Some(version) if version == u64::from(PROTOCOL) => {}
        Some(_) => return Err(Problem::Version.into()),
        None => return Err(Problem::BadQuestion.into()),
    }
    serde_json::from_value(Value::Object(message)).map_err(|_| Problem::BadQuestion.into())
}

fn reply(question: &Question) -> Result<Answer, Refusal> {
    match question {
        Question::Match { origin } => {
            let page = Page::parse(origin)?;
            offers(&page, matching(&open()?.entries()?, &load_usage(), &page))
        }
        Question::Search { origin, query } => {
            if query.len() > MAX_QUERY || query.contains(char::is_control) {
                return Err(Problem::BadQuestion.into());
            }
            let page = Page::parse(origin)?;
            offers(
                &page,
                found(open()?.entries()?, &load_usage(), &page, query),
            )
        }
        Question::Fill {
            origin,
            path,
            fields,
            without_address,
        } => {
            let page = Page::parse(origin)?;
            fill(&page, path, fields, *without_address)
        }
    }
}

fn open() -> Result<Store, Error> {
    Store::open(Store::default_root())
}

fn offers(page: &Page, entries: Vec<Offer>) -> Result<Answer, Refusal> {
    json(&Offers {
        v: PROTOCOL,
        ok: true,
        host: page.host(),
        entries,
    })
    .ok_or_else(|| Problem::Failed.into())
}

/// The address of an entry without decrypting it: what decrypting it taught
/// last time, else its name.
fn known_address(path: &str, record: Option<&Record>) -> Option<Address> {
    record
        .and_then(|record| record.site.as_deref())
        .and_then(Address::parse)
        .or_else(|| Address::from_name(path))
}

fn offer(entry: Entry, usage: &Usage, page: &Page) -> (Option<Nearness>, Offer) {
    let record = usage.record(&entry.path);
    let address = known_address(&entry.path, record);
    let nearness = address.as_ref().and_then(|address| address.nearness(page));
    let offer = Offer {
        fit: match (&address, nearness) {
            (_, Some(_)) => Fit::Here,
            (Some(_), None) => Fit::Elsewhere,
            (None, None) => Fit::Unknown,
        },
        address: address.map(|address| address.to_string()),
        otp: record.and_then(|record| record.has_otp),
        path: entry.path,
    };
    (nearness, offer)
}

/// The entries of the site, the nearest address first, then the most used.
fn matching(entries: &[Entry], usage: &Usage, page: &Page) -> Vec<Offer> {
    let mut entries = entries.to_vec();
    usage.sort(&mut entries, now());
    let mut near: Vec<(Nearness, Offer)> = entries
        .into_iter()
        .filter_map(|entry| {
            let (nearness, offer) = offer(entry, usage, page);
            nearness.map(|nearness| (nearness, offer))
        })
        .collect();
    near.sort_by_key(|(nearness, _)| *nearness);
    near.truncate(MAX_OFFERS);
    near.into_iter().map(|(_, offer)| offer).collect()
}

/// The entries of any site, found by name as everywhere in Chjave. Those of
/// this site come first, and those that would be refused last.
fn found(mut entries: Vec<Entry>, usage: &Usage, page: &Page, query: &str) -> Vec<Offer> {
    usage.sort(&mut entries, now());
    let mut offers: Vec<Offer> = search(&entries, query)
        .into_iter()
        .map(|hit| offer(hit.entry, usage, page).1)
        .collect();
    offers.sort_by_key(|offer| offer.fit);
    offers.truncate(MAX_OFFERS);
    offers
}

/// Whether what the entry says of its site allows this page.
fn check(address: Option<&Address>, page: &Page, without_address: bool) -> Result<(), Refusal> {
    match address {
        Some(address) if address.nearness(page).is_some() => Ok(()),
        // Said by the entry itself: no question changes it.
        Some(address) => Err(Refusal {
            problem: Problem::OtherSite,
            address: Some(address.to_string()),
        }),
        None if without_address => Ok(()),
        None => Err(Problem::NoAddress.into()),
    }
}

fn fill(
    page: &Page,
    path: &str,
    fields: &[Field],
    without_address: bool,
) -> Result<Answer, Refusal> {
    if path.len() > MAX_PATH || fields.is_empty() || fields.len() > 3 {
        return Err(Problem::BadQuestion.into());
    }
    let secret = open()?.read(path)?;
    let allowed = check(
        Address::of_secret(path, &secret).as_ref(),
        page,
        without_address,
    );
    // Learned either way: next time, the right site finds it.
    let mut usage = load_usage();
    usage.learn(path, &secret);
    if allowed.is_ok() {
        usage.mark_used(path, now());
    }
    let _ = usage.save();
    allowed?;

    let asked = |field: Field| fields.contains(&field);
    let code = if asked(Field::Otp) {
        let setup = secret.otp_uri.as_deref().ok_or(Problem::NoOtp)?;
        Some(Zeroizing::new(Totp::from_uri(setup)?.code_at(now()).code))
    } else {
        None
    };
    json(&Fields {
        v: PROTOCOL,
        ok: true,
        username: secret
            .username
            .as_deref()
            .filter(|_| asked(Field::Username)),
        password: Some(secret.password.as_str())
            .filter(|password| asked(Field::Password) && !password.is_empty()),
        otp: code.as_ref().map(|code| code.as_str()),
    })
    .ok_or_else(|| Problem::Failed.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chjave_core::secret::Secret;
    use chjave_core::store::list_entries;
    use serde_json::json;
    use std::fs;

    fn framed(message: &[u8]) -> Vec<u8> {
        let mut bytes = (message.len() as u32).to_ne_bytes().to_vec();
        bytes.extend(message);
        bytes
    }

    fn problem(message: &str) -> Problem {
        understand(message.as_bytes())
            .map(|question| panic!("understood {question:?}"))
            .unwrap_or_else(|refusal| refusal.problem)
    }

    /// Entries that exist by name only: nothing here is ever decrypted.
    fn entries(paths: &[&str]) -> Vec<Entry> {
        let folder = tempfile::tempdir().unwrap();
        for path in paths {
            let file = folder.path().join(format!("{path}.gpg"));
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, "").unwrap();
        }
        list_entries(folder.path()).unwrap()
    }

    fn page(origin: &str) -> Page {
        Page::parse(origin).unwrap()
    }

    fn paths(offers: &[Offer]) -> Vec<&str> {
        offers.iter().map(|offer| offer.path.as_str()).collect()
    }

    #[test]
    fn reads_one_message_and_no_more() {
        let mut input = framed(b"{}");
        input.extend(framed(b"[]"));
        let read = read_message(&mut input.as_slice()).unwrap();
        assert_eq!(read.as_deref(), Some(&b"{}"[..]));
        assert_eq!(read_message(&mut io::empty()).unwrap(), None);
    }

    #[test]
    fn a_length_that_lies_is_refused() {
        let refused = |input: &[u8]| read_message(&mut { input }).unwrap_err().problem;
        // Cut in its length, cut in its text, empty, too long, absurd.
        assert_eq!(refused(&[2, 0]), Problem::BadQuestion);
        assert_eq!(refused(&framed(b"{}")[..5]), Problem::BadQuestion);
        assert_eq!(refused(&framed(b"")), Problem::BadQuestion);
        assert_eq!(
            refused(&framed(&vec![b' '; MAX_QUESTION + 1])),
            Problem::BadQuestion
        );
        assert_eq!(refused(&u32::MAX.to_ne_bytes()), Problem::BadQuestion);
        let longest = framed(&vec![b' '; MAX_QUESTION]);
        assert!(read_message(&mut longest.as_slice()).is_ok());
    }

    #[test]
    fn the_answer_says_its_length_in_bytes() {
        let mut output = Vec::new();
        write_message(&mut output, "é".as_bytes()).unwrap();
        assert_eq!(output, framed("é".as_bytes()));
    }

    #[test]
    fn a_message_of_another_shape_is_refused() {
        for message in [
            "",
            "null",
            "[]",
            "\"match\"",
            "{",
            r#"{"do":"match","origin":"https://a.example"}"#,
            r#"{"v":"1","do":"match","origin":"https://a.example"}"#,
            r#"{"v":-1,"do":"match","origin":"https://a.example"}"#,
            r#"{"v":1}"#,
            r#"{"v":1,"do":"dump"}"#,
            r#"{"v":1,"do":"match"}"#,
            r#"{"v":1,"do":"match","origin":42}"#,
            r#"{"v":1,"do":"match","origin":["https://a.example"]}"#,
            r#"{"v":1,"do":"match","origin":"https://a.example","path":"x"}"#,
            r#"{"v":1,"do":"match","origin":"https://a.example"} {}"#,
            r#"{"v":1,"do":"search","origin":"https://a.example"}"#,
            r#"{"v":1,"do":"fill","origin":"https://a.example","path":"x"}"#,
            r#"{"v":1,"do":"fill","origin":"https://a.example","path":"x","fields":["notes"]}"#,
            r#"{"v":1,"do":"fill","origin":"https://a.example","path":"x","fields":"password"}"#,
            r#"{"v":1,"do":"fill","origin":"https://a.example","path":"x","fields":[],"all":true}"#,
            r#"{"v":1,"do":"fill","origin":"https://a.example","path":"x","fields":["otp"],"without_address":1}"#,
        ] {
            assert_eq!(problem(message), Problem::BadQuestion, "{message}");
        }
        assert_eq!(
            understand(b"{\"v\":1,\"do\":\"match\",\"origin\":\"\xff\"}")
                .unwrap_err()
                .problem,
            Problem::BadQuestion
        );
    }

    #[test]
    fn another_version_is_named_before_anything_else() {
        assert_eq!(problem(r#"{"v":2,"do":"dance"}"#), Problem::Version);
    }

    #[test]
    fn a_page_is_judged_before_the_store_is_opened() {
        for (origin, expected) in [
            ("http://github.com", "insecure"),
            ("https://github.com/login", "bad_origin"),
            ("https://github.com@evil.example", "bad_origin"),
            ("null", "bad_origin"),
        ] {
            for question in [
                json!({ "v": 1, "do": "match", "origin": origin }),
                json!({ "v": 1, "do": "search", "origin": origin, "query": "a" }),
                json!({ "v": 1, "do": "fill", "origin": origin, "path": "perso/github",
                    "fields": ["password"], "without_address": true }),
            ] {
                let said: Value =
                    serde_json::from_slice(&answer(question.to_string().as_bytes())).unwrap();
                assert_eq!(said, json!({ "v": 1, "ok": false, "error": expected }));
            }
        }
    }

    #[test]
    fn what_is_too_long_or_empty_is_refused() {
        let ask = |question: Value| {
            let said: Value =
                serde_json::from_slice(&answer(question.to_string().as_bytes())).unwrap();
            said["error"].as_str().map(str::to_string)
        };
        let origin = "https://github.com";
        for question in [
            json!({ "v": 1, "do": "search", "origin": origin, "query": "a".repeat(MAX_QUERY + 1) }),
            json!({ "v": 1, "do": "search", "origin": origin, "query": "a\nb" }),
            json!({ "v": 1, "do": "fill", "origin": origin, "path": "a".repeat(MAX_PATH + 1),
                "fields": ["password"] }),
            json!({ "v": 1, "do": "fill", "origin": origin, "path": "a", "fields": [] }),
            json!({ "v": 1, "do": "fill", "origin": origin, "path": "a",
                "fields": ["otp", "otp", "otp", "otp"] }),
        ] {
            assert_eq!(ask(question).as_deref(), Some("bad_question"));
        }
    }

    #[test]
    fn a_site_finds_its_entries_by_name_and_by_what_was_learned() {
        let entries = entries(&[
            "indigo/github",
            "perso/github.com",
            "perso/gitlab.com",
            "perso/moved.example",
            "vela/api",
            "vela/unknown",
        ]);
        let mut usage = Usage::default();
        usage.learn("indigo/github", &Secret::parse("pw\nurl: github.com"));
        usage.learn("vela/api", &Secret::parse("pw\nurl: api.github.com"));
        // Named after a site, but its address says another.
        usage.learn("perso/moved.example", &Secret::parse("pw\nurl: github.com"));
        usage.mark_used("perso/github.com", now());

        let offers = matching(&entries, &usage, &page("https://github.com"));
        assert_eq!(
            paths(&offers),
            [
                "perso/github.com",
                "indigo/github",
                "perso/moved.example",
                "vela/api"
            ]
        );
        assert!(offers.iter().all(|offer| offer.fit == Fit::Here));
        assert_eq!(offers[1].otp, Some(false));
        assert!(matching(&entries, &usage, &page("https://moved.example")).is_empty());
        assert!(matching(&entries, &usage, &page("https://github.com.evil.example")).is_empty());
    }

    #[test]
    fn a_search_says_which_ones_are_for_another_site() {
        let entries = entries(&["indigo/gitlab.com", "perso/github", "vela/github.com"]);
        let page = page("https://github.com");
        let offers = found(entries, &Usage::default(), &page, "git");
        let said: Vec<_> = offers
            .iter()
            .map(|offer| (offer.path.as_str(), offer.fit))
            .collect();
        assert_eq!(
            said,
            [
                ("vela/github.com", Fit::Here),
                ("perso/github", Fit::Unknown),
                ("indigo/gitlab.com", Fit::Elsewhere),
            ]
        );
    }

    #[test]
    fn the_list_is_never_longer_than_said() {
        let names: Vec<String> = (0..80).map(|n| format!("n{n}/github.com")).collect();
        let entries = entries(&names.iter().map(String::as_str).collect::<Vec<_>>());
        let page = page("https://github.com");
        let usage = Usage::default();
        assert_eq!(matching(&entries, &usage, &page).len(), MAX_OFFERS);
        assert_eq!(found(entries, &usage, &page, "github").len(), MAX_OFFERS);
    }

    #[test]
    fn another_site_is_refused_even_when_the_person_insists() {
        let page = page("https://github.com");
        let address = Address::parse("gitlab.com");
        for insists in [false, true] {
            let refusal = check(address.as_ref(), &page, insists).unwrap_err();
            assert_eq!(refusal.problem, Problem::OtherSite);
            assert_eq!(refusal.address.as_deref(), Some("gitlab.com"));
        }
        assert_eq!(
            check(None, &page, false).unwrap_err().problem,
            Problem::NoAddress
        );
        assert!(check(None, &page, true).is_ok());
        assert!(check(Address::parse("github.com").as_ref(), &page, false).is_ok());
    }
}
