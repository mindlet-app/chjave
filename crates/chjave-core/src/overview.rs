//! A folder at a glance: what is known of a client, or of any folder,
//! without decrypting anything.
//!
//! It is made of the names of the entries, of what Chjave noted when one was
//! opened on this Mac (`crate::usage`), and of the Git history. An entry never
//! opened here only has its name: an interface says so.

use std::path::Path;

use crate::dev::Day;
use crate::error::Result;
use crate::git::Commit;
use crate::store::{Entry, Store};
use crate::usage::Usage;

/// What a folder holds. Each entry is there once.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Overview {
    /// The secrets for developers: the one that expires first on top, those
    /// without an expiry last.
    pub keys: Vec<Entry>,
    /// The other entries, by subfolder.
    pub places: Vec<Place>,
}

/// A folder right inside the one looked at: "prod", "dev".
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Place {
    /// "prod". Empty for what sits right in the folder, always first.
    pub name: String,
    pub accounts: Vec<Entry>,
    /// How many of the `keys` of the overview are in there.
    pub keys: usize,
}

/// Sorts out what `folder` holds, subfolders included.
pub fn overview(folder: &str, entries: &[Entry], usage: &Usage) -> Overview {
    let prefix = if folder.is_empty() {
        String::new()
    } else {
        format!("{folder}/")
    };
    let mut overview = Overview::default();
    for entry in entries {
        let Some(inside) = entry.path.strip_prefix(&prefix) else {
            continue;
        };
        let name = inside.split_once('/').map_or("", |(place, _)| place);
        let found = overview.places.iter().position(|place| place.name == name);
        let index = found.unwrap_or_else(|| {
            overview.places.push(Place {
                name: name.to_string(),
                ..Place::default()
            });
            overview.places.len() - 1
        });
        if is_key(entry, usage) {
            overview.places[index].keys += 1;
            overview.keys.push(entry.clone());
        } else {
            overview.places[index].accounts.push(entry.clone());
        }
    }
    let by_name = |a: &str, b: &str| (a.to_lowercase(), a).cmp(&(b.to_lowercase(), b));
    overview.places.sort_by(|a, b| by_name(&a.name, &b.name));
    for place in &mut overview.places {
        place.accounts.sort_by(|a, b| by_name(&a.path, &b.path));
    }
    let days_left = |entry: &Entry| {
        let expires = usage.record(&entry.path)?.expires.as_deref()?;
        Some(Day::parse(expires)?.days())
    };
    overview.keys.sort_by(|a, b| {
        let day = |entry| days_left(entry).unwrap_or(i64::MAX);
        day(a).cmp(&day(b)).then_with(|| by_name(&a.path, &b.path))
    });
    overview
}

/// A secret for developers: it has a variable or an expiry, or it sits in a
/// folder named `dev`, which is known before it is opened.
fn is_key(entry: &Entry, usage: &Usage) -> bool {
    let is_known = usage
        .record(&entry.path)
        .is_some_and(|record| record.env.is_some() || record.expires.is_some());
    is_known || entry.folder.split('/').any(|part| part == "dev")
}

/// The last change of anything in `folder` ("" for the whole store): who,
/// when, what. None when the store has no history.
pub fn last_change(store: &Store, folder: &str) -> Result<Option<Commit>> {
    let path = (!folder.is_empty()).then(|| Path::new(folder));
    Ok(store.repository()?.log(1, path)?.into_iter().next())
}

/// The website of an address: "https://github.com" for
/// "github.com/login". What comes before and after the host is dropped: a
/// password or a token can hide there. None for what a browser does not open.
pub fn site(address: &str) -> Option<String> {
    let address = address.trim();
    let (scheme, rest) = match address.split_once("://") {
        Some((scheme, rest)) => (scheme.to_lowercase(), rest),
        None => ("https".to_string(), address),
    };
    if scheme != "https" && scheme != "http" {
        return None;
    }
    let authority = rest.split(['/', '?', '#', '\\']).next()?;
    let host = match authority.rsplit_once('@') {
        // "ada@example.com" is a mailbox, "https://ada@example.com" a site.
        Some(_) if !address.contains("://") => return None,
        Some((_, host)) => host,
        None => authority,
    }
    .to_lowercase();
    let (name, port) = host.split_once(':').unwrap_or((&host, ""));
    let is_name = name.starts_with(char::is_alphanumeric)
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '.' | '-' | '_'));
    // Without a scheme, one word is a remark, not an address.
    let is_address = address.contains("://") || name.contains('.') || name == "localhost";
    (is_name && is_address && port.chars().all(|c| c.is_ascii_digit()))
        .then(|| format!("{scheme}://{host}"))
}

/// The website an entry is named after: "https://github.com" for
/// "perso/github.com". Known without opening it.
pub fn site_in_name(name: &str) -> Option<String> {
    /// Endings of files people keep in a store, never of a site they log in to.
    const FILES: &[&str] = &[
        "asc", "bak", "cer", "cert", "conf", "crt", "csr", "csv", "env", "gpg", "json", "key",
        "pem", "pfx", "ppk", "pub", "sql", "toml", "txt", "xml", "yaml", "yml", "zip",
    ];
    let (_, ending) = name.rsplit_once('.')?;
    let is_domain = ending.len() >= 2
        && ending.chars().all(|c| c.is_ascii_alphabetic())
        && !FILES.contains(&ending.to_lowercase().as_str())
        && !name.contains(['/', ':', '?', '#'])
        && name.split('.').all(|label| !label.is_empty());
    is_domain.then(|| site(name)).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secret::Secret;

    fn entries(paths: &[&str]) -> Vec<Entry> {
        paths
            .iter()
            .map(|path| Entry::from_path(path.to_string()))
            .collect()
    }

    fn paths(entries: &[Entry]) -> Vec<&str> {
        entries.iter().map(|entry| entry.path.as_str()).collect()
    }

    /// Two clients, as in a real store. "indigo-old" is another folder.
    const STORE: &[&str] = &[
        "clients/indigo-old/ovh",
        "clients/indigo/dev/mailer",
        "clients/indigo/dev/stripe",
        "clients/indigo/prod/eu/postgres",
        "clients/indigo/prod/ovh",
        "clients/indigo/prod/stripe",
        "clients/indigo/registrar",
        "clients/vela/ovh",
        "perso/github",
    ];

    #[test]
    fn sorts_out_a_client_by_subfolder() {
        let overview = overview("clients/indigo", &entries(STORE), &Usage::default());
        let places: Vec<(&str, Vec<&str>, usize)> = overview
            .places
            .iter()
            .map(|place| (place.name.as_str(), paths(&place.accounts), place.keys))
            .collect();
        assert_eq!(
            places,
            [
                ("", vec!["clients/indigo/registrar"], 0),
                ("dev", vec![], 2),
                (
                    "prod",
                    vec![
                        "clients/indigo/prod/eu/postgres",
                        "clients/indigo/prod/ovh",
                        "clients/indigo/prod/stripe",
                    ],
                    0
                ),
            ]
        );
        // Never opened, but in a folder named "dev".
        assert_eq!(
            paths(&overview.keys),
            ["clients/indigo/dev/mailer", "clients/indigo/dev/stripe"]
        );
    }

    #[test]
    fn the_key_that_expires_first_is_on_top() {
        let mut usage = Usage::default();
        for (path, text) in [
            ("clients/indigo/dev/mailer", "x\nenv: MAILER"),
            ("clients/indigo/dev/stripe", "x\nexpires: 2027-03-01"),
            (
                "clients/indigo/prod/stripe",
                "x\nenv: STRIPE\nexpires: 2027-01-12",
            ),
            // Not a date: it cannot be ranked, it is not lost either.
            ("clients/indigo/prod/ovh", "x\nexpires: next spring"),
        ] {
            usage.learn(path, &Secret::parse(text));
        }
        let overview = overview("clients/indigo", &entries(STORE), &usage);
        assert_eq!(
            paths(&overview.keys),
            [
                "clients/indigo/prod/stripe",
                "clients/indigo/dev/stripe",
                "clients/indigo/dev/mailer",
                "clients/indigo/prod/ovh",
            ]
        );
    }

    #[test]
    fn the_whole_store_is_a_folder_too() {
        let overview = overview("", &entries(STORE), &Usage::default());
        let names: Vec<&str> = overview
            .places
            .iter()
            .map(|place| place.name.as_str())
            .collect();
        assert_eq!(names, ["clients", "perso"]);
        assert!(
            super::overview("nothing", &entries(STORE), &Usage::default())
                .places
                .is_empty()
        );
    }

    #[test]
    fn keeps_the_website_of_an_address() {
        for (address, expected) in [
            ("https://github.com/login?next=/", "https://github.com"),
            ("github.com", "https://github.com"),
            ("Console.Example.com/#/home", "https://console.example.com"),
            ("http://localhost:3000/admin", "http://localhost:3000"),
            ("localhost:3000", "https://localhost:3000"),
            (
                "https://ada:pass@shop.example.com",
                "https://shop.example.com",
            ),
            ("https://nas", "https://nas"),
        ] {
            assert_eq!(site(address).as_deref(), Some(expected), "{address}");
        }
        for address in [
            "",
            "ada@example.com",
            "mailto:ada@example.com",
            "ssh://git@example.com",
            "postgres://u:p@db.example.com/x",
            "javascript:alert(1)",
            "the blue one",
            "intranet",
            "https://",
        ] {
            assert_eq!(site(address), None, "{address}");
        }
    }

    #[test]
    fn a_name_can_be_a_website() {
        assert_eq!(
            site_in_name("chorus-pro.gouv.fr").as_deref(),
            Some("https://chorus-pro.gouv.fr")
        );
        for name in [
            "github",
            "hello@example.org",
            "id_ed25519.pub",
            "AuthKey_ABC.p8",
            "backup.json",
            "v1.2",
            "..",
        ] {
            assert_eq!(site_in_name(name), None, "{name}");
        }
    }
}
