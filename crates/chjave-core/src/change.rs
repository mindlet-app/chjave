//! Reading back the history the store writes.
//!
//! Every change Chjave makes is one commit, with a message such as
//! "Add mindlet/github" or "Edit mindlet/github: password, notes". Here a
//! message becomes "what happened, to which entry, in which fields", so an
//! interface can say it in its own words and language.

/// What a change did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Added,
    Edited,
    Removed,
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
    /// "otp", "notes". Never their values.
    pub fields: Vec<String>,
}

impl Change {
    /// Understands a commit message. Never fails: a message written by
    /// someone else, or by `pass` itself, is `Kind::Other`.
    pub fn read(message: &str) -> Self {
        let known = [
            ("Add ", Kind::Added),
            ("Edit ", Kind::Edited),
            ("Remove ", Kind::Removed),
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
            };
        }
        Self {
            kind: Kind::Other,
            path: String::new(),
            fields: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    }

    #[test]
    fn leaves_other_messages_alone() {
        for message in [
            "Create the password store",
            "Add the sample entries",
            "Add ",
            "",
        ] {
            let change = Change::read(message);
            assert_eq!(change.kind, Kind::Other, "{message}");
            assert!(change.path.is_empty());
        }
    }
}
