//! Reading back the history the store writes.
//!
//! Every change Chjave makes is one commit, with a message such as
//! "Add mindlet/github" or "Edit mindlet/github: password, notes". Here a
//! message becomes "what happened, to which entry, in which fields", so an
//! interface can say it in its own words and language.

/// The first commit of a shared folder.
pub(crate) const FIRST_OF_SPACE: &str = "Create the shared folder";

/// What a change did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Added,
    Edited,
    Removed,
    /// The entry got another name, or moved to another folder.
    Renamed,
    /// Fields of an old version came back.
    Restored,
    /// A conflict between two sides was settled: "Settle a/b, c/d".
    Settled,
    /// Entries came from another password manager: "Import 38 entries".
    /// `path` holds the number.
    Imported,
    /// A person can now decrypt a folder: "Share clients with Camille
    /// Rossi". `path` is the folder, "/" for the whole store; `previous`
    /// the person.
    Shared,
    /// A person can no longer decrypt what is written next in a folder:
    /// "Unshare clients from Camille Rossi". The lines after the subject,
    /// "Change clients/ovh", name the passwords to change.
    Unshared,
    /// A folder got its own repository, to be shared: `path` is the folder,
    /// "/" when the repository itself says so.
    Opened,
    /// A person joined a shared folder and left their public key in it:
    /// `previous` is the person. With no person, this store joined `path`.
    Joined,
    /// A shared folder was taken off this store.
    Left,
    /// Files were added to an entry: "Add file to clients/ovh:
    /// contract.pdf". `fields` are their names. A name may hold spaces, so
    /// it comes last; it cannot hold a "/", so " / " separates two.
    FileAdded,
    /// Files of an entry got another content.
    FileReplaced,
    /// Files of an entry were deleted.
    FileRemoved,
    /// A file of an entry got another name, `fields`; `previous` is the one
    /// it had.
    FileRenamed,
    /// A commit Chjave did not write: only its message is known.
    Other,
}

/// One change of the history, understood.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub kind: Kind,
    /// The entry: "mindlet/github". Empty for `Kind::Other`.
    pub path: String,
    /// The fields an edit touched, by name: "password", "username", "url",
    /// "otp", "notes". Never their values. For what happens to the files of
    /// an entry, their names.
    pub fields: Vec<String>,
    /// For `Kind::Renamed`, the name the entry had before; for
    /// `Kind::Shared`, `Kind::Unshared` and `Kind::Joined`, the person.
    /// Empty otherwise.
    pub previous: String,
}

impl Change {
    /// Understands a commit message. Never fails: a message written by
    /// someone else, or by `pass` itself, is `Kind::Other`.
    pub fn read(message: &str) -> Self {
        // The subject alone: what follows is detail.
        let message = message.lines().next().unwrap_or_default();
        if let Some(change) = Self::read_files(message) {
            return change;
        }
        if let Some(change) = Self::read_rename(message) {
            return change;
        }
        for (prefix, word, kind) in [
            ("Share ", " with ", Kind::Shared),
            ("Unshare ", " from ", Kind::Unshared),
        ] {
            if let Some((folder, person)) = message
                .strip_prefix(prefix)
                .and_then(|rest| rest.split_once(word))
                && !folder.is_empty()
                && !folder.contains(char::is_whitespace)
                && !person.trim().is_empty()
            {
                return Self {
                    kind,
                    path: folder.to_string(),
                    fields: Vec::new(),
                    previous: person.trim().to_string(),
                };
            }
        }
        if let Some(change) = Self::read_space(message) {
            return change;
        }
        if let Some(rest) = message.strip_prefix("Settle ") {
            let paths: Vec<String> = rest.split(", ").map(str::to_string).collect();
            if paths
                .iter()
                .all(|path| !path.is_empty() && !path.contains(char::is_whitespace))
            {
                return Self {
                    kind: Kind::Settled,
                    path: paths.join(", "),
                    fields: Vec::new(),
                    previous: String::new(),
                };
            }
        }
        if let Some(count) = message
            .strip_prefix("Import ")
            .and_then(|rest| rest.strip_suffix(" entries"))
            .filter(|count| count.parse::<u32>().is_ok())
        {
            return Self {
                kind: Kind::Imported,
                path: count.to_string(),
                fields: Vec::new(),
                previous: String::new(),
            };
        }
        let known = [
            ("Add ", Kind::Added),
            ("Edit ", Kind::Edited),
            ("Remove ", Kind::Removed),
            ("Restore ", Kind::Restored),
        ];
        for (prefix, kind) in known {
            let Some(rest) = message.strip_prefix(prefix) else {
                continue;
            };
            // "Edit mindlet/github: password, notes": the fields follow the path.
            let (path, fields) = rest.split_once(": ").unwrap_or((rest, ""));
            // An entry name has no space: "Add the sample entries" is not ours.
            if path.is_empty() || path.contains(char::is_whitespace) {
                break;
            }
            return Self {
                kind,
                path: path.to_string(),
                fields: fields
                    .split(", ")
                    .filter(|field| !field.is_empty())
                    .map(str::to_string)
                    .collect(),
                previous: String::new(),
            };
        }
        Self {
            kind: Kind::Other,
            path: String::new(),
            fields: Vec::new(),
            previous: String::new(),
        }
    }

    /// What happens to the files of an entry.
    fn read_files(message: &str) -> Option<Self> {
        let (rest, kind) = [
            ("Add file to ", Kind::FileAdded),
            ("Replace file in ", Kind::FileReplaced),
            ("Remove file from ", Kind::FileRemoved),
            ("Rename file in ", Kind::FileRenamed),
        ]
        .into_iter()
        .find_map(|(prefix, kind)| Some((message.strip_prefix(prefix)?, kind)))?;
        let (path, names) = rest.split_once(": ")?;
        let mut names: Vec<String> = names.split(" / ").map(str::to_string).collect();
        let is_whole = !path.is_empty() && names.iter().all(|name| !name.trim().is_empty());
        let previous = match kind {
            Kind::FileRenamed if names.len() == 2 => names.remove(0),
            Kind::FileRenamed => return None,
            _ => String::new(),
        };
        is_whole.then(|| Self {
            kind,
            path: path.to_string(),
            fields: names,
            previous,
        })
    }

    /// What happens to a shared folder as a whole.
    fn read_space(message: &str) -> Option<Self> {
        let change = |kind, path: &str, previous: &str| {
            Some(Self {
                kind,
                path: path.to_string(),
                fields: Vec::new(),
                previous: previous.to_string(),
            })
        };
        if message == FIRST_OF_SPACE {
            return change(Kind::Opened, "/", "");
        }
        if let Some(person) = message.strip_prefix("Leave the public key of ") {
            return change(Kind::Joined, "/", person.trim());
        }
        if let Some(folder) = message
            .strip_prefix("Give ")
            .and_then(|rest| rest.strip_suffix(" its own repository"))
        {
            return change(Kind::Opened, folder, "");
        }
        for (prefix, kind) in [("Join ", Kind::Joined), ("Leave ", Kind::Left)] {
            if let Some(folder) = message.strip_prefix(prefix)
                && !folder.is_empty()
                && !folder.contains(char::is_whitespace)
            {
                return change(kind, folder, "");
            }
        }
        None
    }

    /// "Rename perso/forum to archive/forum", as Chjave writes it, or with
    /// the final dot `pass mv` adds.
    fn read_rename(message: &str) -> Option<Self> {
        let rest = message.strip_prefix("Rename ")?;
        let rest = rest.strip_suffix('.').unwrap_or(rest);
        let (from, to) = rest.split_once(" to ")?;
        let is_name = |part: &str| !part.is_empty() && !part.contains(char::is_whitespace);
        (is_name(from) && is_name(to)).then(|| Self {
            kind: Kind::Renamed,
            path: to.to_string(),
            fields: Vec::new(),
            previous: from.to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_happens_to_a_shared_folder() {
        let read = |message: &str| {
            let change = Change::read(message);
            (change.kind, change.path, change.previous)
        };
        let is = |kind, path: &str, previous: &str| (kind, path.to_string(), previous.to_string());
        assert_eq!(read(FIRST_OF_SPACE), is(Kind::Opened, "/", ""));
        assert_eq!(
            read("Give acme its own repository"),
            is(Kind::Opened, "acme", "")
        );
        assert_eq!(
            read("Leave the public key of Nour Vela"),
            is(Kind::Joined, "/", "Nour Vela")
        );
        assert_eq!(read("Join acme"), is(Kind::Joined, "acme", ""));
        assert_eq!(read("Leave acme"), is(Kind::Left, "acme", ""));
        // Words anybody could write.
        assert_eq!(read("Join the team"), is(Kind::Other, "", ""));
    }

    #[test]
    fn reads_the_messages_the_store_writes() {
        let added = Change::read("Add mindlet/github");
        assert_eq!(added.kind, Kind::Added);
        assert_eq!(added.path, "mindlet/github");
        assert!(added.fields.is_empty());

        let edited = Change::read("Edit mindlet/github: password, notes");
        assert_eq!(edited.kind, Kind::Edited);
        assert_eq!(edited.path, "mindlet/github");
        assert_eq!(edited.fields, ["password", "notes"]);

        assert_eq!(Change::read("Edit qonto").fields, Vec::<String>::new());
        assert_eq!(Change::read("Remove perso/forum").kind, Kind::Removed);
        let restored = Change::read("Restore mindlet/github: password");
        assert_eq!(restored.kind, Kind::Restored);
        assert_eq!(restored.fields, ["password"]);

        let renamed = Change::read("Rename perso/forum to archive/forum");
        assert_eq!(renamed.kind, Kind::Renamed);
        assert_eq!(renamed.path, "archive/forum");
        assert_eq!(renamed.previous, "perso/forum");
        // `pass mv` ends its message with a dot.
        assert_eq!(Change::read("Rename a to b.").path, "b");

        let shared = Change::read("Share clients with Camille Rossi");
        assert_eq!(shared.kind, Kind::Shared);
        assert_eq!(shared.path, "clients");
        assert_eq!(shared.previous, "Camille Rossi");
        let unshared = Change::read("Unshare clients from Camille Rossi\n\nChange clients/ovh");
        assert_eq!(unshared.kind, Kind::Unshared);
        assert_eq!(unshared.previous, "Camille Rossi");
    }

    #[test]
    fn what_happens_to_the_files_of_an_entry() {
        let read = |message: &str| {
            let change = Change::read(message);
            (
                change.kind,
                change.path,
                change.fields.join("|"),
                change.previous,
            )
        };
        let is = |kind, fields: &str, previous: &str| {
            (
                kind,
                "clients/ovh".to_string(),
                fields.to_string(),
                previous.to_string(),
            )
        };
        assert_eq!(
            read("Add file to clients/ovh: Contrat signé.pdf / a: b, c.txt"),
            is(Kind::FileAdded, "Contrat signé.pdf|a: b, c.txt", "")
        );
        assert_eq!(
            read("Replace file in clients/ovh: key.p8"),
            is(Kind::FileReplaced, "key.p8", "")
        );
        assert_eq!(
            read("Remove file from clients/ovh: key.p8"),
            is(Kind::FileRemoved, "key.p8", "")
        );
        assert_eq!(
            read("Rename file in clients/ovh: from a to b.txt / c.txt"),
            is(Kind::FileRenamed, "c.txt", "from a to b.txt")
        );
        assert_eq!(Change::read("Add file to the list").kind, Kind::Other);
    }

    #[test]
    fn leaves_other_messages_alone() {
        for message in [
            "Create the password store",
            "Add the sample entries",
            "Add ",
            "Rename the folder to something",
            "",
        ] {
            let change = Change::read(message);
            assert_eq!(change.kind, Kind::Other, "{message}");
            assert!(change.path.is_empty());
        }
    }
}
