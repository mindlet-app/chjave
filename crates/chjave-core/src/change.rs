//! Reading back the history the store writes.
//!
//! Every change Chjave makes is one commit, with a message such as
//! "Add mindlet/github" or "Edit mindlet/github: password, notes". Here a
//! message becomes "what happened, to which entry, in which fields", so an
//! interface can say it in its own words and language.
//!
//! A name may hold a space, and then a message may leave a doubt: "Add my
//! bank" is an entry, "Add the sample entries" a sentence. A name with a
//! folder in front, or followed by fields, leaves none. For the others,
//! [`Change::read_about`] is told the name.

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

/// How the message of the commit that takes someone off a folder starts.
pub(crate) const UNSHARE: &str = "Unshare ";
/// How each line of that message that names a password to change starts.
pub(crate) const TO_CHANGE: &str = "Change ";

/// The passwords the commit that took someone off said to change, from what
/// follows its subject.
pub(crate) fn passwords_to_change(body: &str) -> Vec<String> {
    body.lines()
        .filter_map(|line| line.trim().strip_prefix(TO_CHANGE))
        .map(str::to_string)
        .collect()
}

/// The fields an edit can name: see [`crate::secret::Secret::changed_fields`].
const FIELDS: &[&str] = &[
    "password", "username", "url", "env", "expires", "otp", "notes",
];

impl Change {
    /// Understands a commit message. Never fails: a message written by
    /// someone else, or by `pass` itself, is `Kind::Other`.
    pub fn read(message: &str) -> Self {
        Self::understand(message, None)
    }

    /// The same, when the name of the entry or folder is known: it is then
    /// recognised whatever it holds. The answer may be about another one.
    pub fn read_about(message: &str, name: &str) -> Self {
        Self::understand(message, Some(name))
    }

    fn understand(message: &str, known: Option<&str>) -> Self {
        // The subject alone: what follows is detail.
        let message = message.lines().next().unwrap_or_default();
        Self::read_files(message, known)
            .or_else(|| Self::read_rename(message, known))
            .or_else(|| Self::read_sharing(message, known))
            .or_else(|| Self::read_space(message, known))
            .or_else(|| Self::read_many(message, known))
            .or_else(|| Self::read_entry(message, known))
            .unwrap_or_else(|| Self::about(Kind::Other, "", ""))
    }

    fn about(kind: Kind, path: &str, previous: &str) -> Self {
        Self {
            kind,
            path: path.to_string(),
            fields: Vec::new(),
            previous: previous.to_string(),
        }
    }

    /// "Edit mindlet/github: password, notes": one entry, and its fields.
    fn read_entry(message: &str, known: Option<&str>) -> Option<Self> {
        let (kind, rest) = [
            ("Add ", Kind::Added),
            ("Edit ", Kind::Edited),
            ("Remove ", Kind::Removed),
            ("Restore ", Kind::Restored),
        ]
        .into_iter()
        .find_map(|(verb, kind)| Some((kind, message.strip_prefix(verb)?)))?;
        if known == Some(rest) {
            return Some(Self::about(kind, rest, ""));
        }
        let (path, fields) = rest.rsplit_once(": ").unwrap_or((rest, ""));
        let fields: Vec<String> = fields
            .split(", ")
            .filter(|field| !field.is_empty())
            .map(str::to_string)
            .collect();
        // Nobody writes a sentence that ends with these words.
        let has_fields =
            !fields.is_empty() && fields.iter().all(|field| FIELDS.contains(&field.as_str()));
        let is_ours = is_name(path, known) || (has_fields && could_be_name(path));
        is_ours.then(|| Self {
            fields,
            ..Self::about(kind, path, "")
        })
    }

    /// "Share clients with Camille Rossi", "Unshare clients from Camille
    /// Rossi".
    fn read_sharing(message: &str, known: Option<&str>) -> Option<Self> {
        let (kind, rest, word) = [
            ("Share ", " with ", Kind::Shared),
            (UNSHARE, " from ", Kind::Unshared),
        ]
        .into_iter()
        .find_map(|(verb, word, kind)| Some((kind, message.strip_prefix(verb)?, word)))?;
        splits(rest, word)
            .find(|(folder, person)| is_name(folder, known) && !person.trim().is_empty())
            .map(|(folder, person)| Self::about(kind, folder, person.trim()))
    }

    /// "Settle a/b, c/d" and "Import 38 entries": several entries at once.
    fn read_many(message: &str, known: Option<&str>) -> Option<Self> {
        if let Some(rest) = message.strip_prefix("Settle ") {
            return rest
                .split(", ")
                .all(|path| is_name(path, known))
                .then(|| Self::about(Kind::Settled, rest, ""));
        }
        let count = message.strip_prefix("Import ")?.strip_suffix(" entries")?;
        count.parse::<u32>().ok()?;
        Some(Self::about(Kind::Imported, count, ""))
    }

    /// What happens to the files of an entry: "Add file to clients/ovh:
    /// contrat.pdf / codes.txt".
    fn read_files(message: &str, known: Option<&str>) -> Option<Self> {
        let (rest, kind) = [
            ("Add file to ", Kind::FileAdded),
            ("Replace file in ", Kind::FileReplaced),
            ("Remove file from ", Kind::FileRemoved),
            ("Rename file in ", Kind::FileRenamed),
        ]
        .into_iter()
        .find_map(|(prefix, kind)| Some((message.strip_prefix(prefix)?, kind)))?;
        // A name can hold ": " too, the one of a file above all: the entry
        // that is known first, else the shortest name.
        let (path, names) = splits(rest, ": ")
            .find(|(path, _)| known == Some(path))
            .or_else(|| splits(rest, ": ").find(|(path, _)| could_be_name(path)))?;
        let mut names: Vec<String> = names.split(" / ").map(str::to_string).collect();
        if names.iter().any(|name| name.trim().is_empty()) {
            return None;
        }
        let previous = match kind {
            Kind::FileRenamed if names.len() == 2 => names.remove(0),
            Kind::FileRenamed => return None,
            _ => String::new(),
        };
        Some(Self {
            fields: names,
            ..Self::about(kind, path, &previous)
        })
    }

    /// What happens to a shared folder as a whole.
    fn read_space(message: &str, known: Option<&str>) -> Option<Self> {
        if message == FIRST_OF_SPACE {
            return Some(Self::about(Kind::Opened, "/", ""));
        }
        if let Some(person) = message.strip_prefix("Leave the public key of ") {
            return Some(Self::about(Kind::Joined, "/", person.trim()));
        }
        if let Some(folder) = message
            .strip_prefix("Give ")
            .and_then(|rest| rest.strip_suffix(" its own repository"))
        {
            return Some(Self::about(Kind::Opened, folder, ""));
        }
        [("Join ", Kind::Joined), ("Leave ", Kind::Left)]
            .into_iter()
            .find_map(|(verb, kind)| Some((kind, message.strip_prefix(verb)?)))
            .filter(|(_, folder)| is_name(folder, known))
            .map(|(kind, folder)| Self::about(kind, folder, ""))
    }

    /// "Rename perso/forum to archive/forum", as Chjave writes it, or with
    /// the final dot `pass mv` adds.
    fn read_rename(message: &str, known: Option<&str>) -> Option<Self> {
        let rest = message.strip_prefix("Rename ")?;
        let rest = rest.strip_suffix('.').unwrap_or(rest);
        // One name that leaves no doubt settles the other: "Rename my
        // bank to home/my bank".
        let is_certain = |name: &str| known == Some(name) || is_path(name);
        splits(rest, " to ")
            .find(|(from, to)| {
                (is_name(from, known) && is_name(to, known))
                    || ((is_certain(from) || is_certain(to))
                        && could_be_name(from)
                        && could_be_name(to))
            })
            .map(|(from, to)| Self::about(Kind::Renamed, to, from))
    }
}

/// Every way to cut `text` at `word`: more than one when a name holds it.
fn splits<'a>(text: &'a str, word: &'a str) -> impl Iterator<Item = (&'a str, &'a str)> {
    text.match_indices(word)
        .map(move |(at, word)| (&text[..at], &text[at + word.len()..]))
}

/// True when `text` is a name for sure.
fn is_name(text: &str, known: Option<&str>) -> bool {
    let is_one_word = !text.is_empty() && !text.contains(char::is_whitespace);
    is_one_word || known == Some(text) || is_path(text)
}

/// True for a name with spaces that no sentence looks like: it has a folder
/// in front. `pass` ends its own sentences with a dot: "Add given password
/// for perso/forum to store."
fn is_path(text: &str) -> bool {
    text.contains('/') && !text.ends_with('.') && could_be_name(text)
}

/// The rule of the store for a name: no empty part, no space around one.
fn could_be_name(text: &str) -> bool {
    text.split('/')
        .all(|part| !part.is_empty() && part.trim() == part)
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
        // The name of an entry can hold a space, and what cuts the message.
        let change = Change::read("Add file to mon compte: key.p8");
        assert_eq!(
            (change.path.as_str(), change.fields.join("|").as_str()),
            ("mon compte", "key.p8")
        );
        let change = Change::read_about("Add file to ovh: prod: a: b.txt", "ovh: prod");
        assert_eq!(
            (change.path.as_str(), change.fields.join("|").as_str()),
            ("ovh: prod", "a: b.txt")
        );
    }

    #[test]
    fn a_name_with_a_space_is_read_when_there_is_no_doubt() {
        let read = |message: &str| {
            let change = Change::read(message);
            (change.kind, change.path, change.previous)
        };
        let is = |kind, path: &str, previous: &str| (kind, path.to_string(), previous.to_string());
        let compte = "perso/mon compte";
        assert_eq!(read("Add perso/mon compte"), is(Kind::Added, compte, ""));
        assert_eq!(
            read("Join perso/la team"),
            is(Kind::Joined, "perso/la team", "")
        );
        assert_eq!(
            read("Settle perso/mon compte, ovh"),
            is(Kind::Settled, "perso/mon compte, ovh", "")
        );
        assert_eq!(
            read("Share nos clients/aurore with Nour Vela"),
            is(Kind::Shared, "nos clients/aurore", "Nour Vela")
        );
        // The fields say it is an entry, even without a folder.
        let edited = Change::read("Edit mon compte: password, otp");
        assert_eq!(
            (edited.kind, edited.path.as_str()),
            (Kind::Edited, "mon compte")
        );
        assert_eq!(edited.fields, ["password", "otp"]);
        // One name settles the other.
        assert_eq!(
            read("Rename mon compte to perso/mon compte"),
            is(Kind::Renamed, compte, "mon compte")
        );
    }

    #[test]
    fn a_known_name_settles_the_rest() {
        let about = |message: &str, name: &str| {
            let change = Change::read_about(message, name);
            (change.kind, change.path, change.previous)
        };
        let is = |kind, path: &str, previous: &str| (kind, path.to_string(), previous.to_string());
        assert_eq!(Change::read("Add mon compte").kind, Kind::Other);
        assert_eq!(
            about("Add mon compte", "mon compte"),
            is(Kind::Added, "mon compte", "")
        );
        assert_eq!(
            about("Share nos clients with Nour", "nos clients"),
            is(Kind::Shared, "nos clients", "Nour")
        );
        assert_eq!(
            about("Rename le code to mon compte", "mon compte"),
            is(Kind::Renamed, "mon compte", "le code")
        );
        // Even one that holds the word a rename is cut at.
        assert_eq!(
            about("Rename a to b to c d", "c d"),
            is(Kind::Renamed, "c d", "a to b")
        );
        // Told about one, it still reads the other.
        assert_eq!(
            about("Edit mon compte pro: password", "mon compte"),
            is(Kind::Edited, "mon compte pro", "")
        );
        assert_eq!(about("Add mon compte pro", "mon compte").0, Kind::Other);
    }

    #[test]
    fn leaves_other_messages_alone() {
        for message in [
            "Create the password store",
            "Add the sample entries",
            "Add ",
            "Rename the folder to something",
            "",
            // What `pass` writes itself.
            "Add given password for perso/forum to store.",
            "Edit password for perso/forum using vim.",
            "Remove perso/forum from store.",
            // A sentence with a slash is not a path.
            "Add clients/ and perso/ to the store",
        ] {
            let change = Change::read(message);
            assert_eq!(change.kind, Kind::Other, "{message}");
            assert!(change.path.is_empty());
        }
    }
}
