//! `${VAR}` in the values of a `.env.chjave` file.
//!
//! ```text
//! DB_PASSWORD=chjave://mindlet/dev/postgres
//! DB_HOST=${DB_HOST:-localhost}
//! DATABASE_URL=postgres://app:${DB_PASSWORD}@${DB_HOST}/app
//! ```
//!
//! A variable is looked for in the lines above, then in the environment
//! Chjave was started with. A line never sees the ones below it: two
//! variables cannot wait for each other, and there is no loop to detect.
//!
//! Two forms only, `${NAME}` and `${NAME:-default}` (the default stands in
//! for a variable that is not set, or empty). This is not a shell: there is
//! no command to run, and what a variable holds is put in as it is, never
//! read again. A password made of `${HOME}` or `$(rm)` stays those letters.
//!
//! What is not one of the two forms keeps its letters: `$HOME`, `$5`, `${1}`,
//! `$(date)`. A form that starts like one, `${NAME:?…}`, is an error rather
//! than a value nobody meant. For a `${NAME}` that must stay as written,
//! there are single quotes, or `\${NAME}`.

use std::collections::HashMap;

use zeroize::Zeroizing;

use crate::dev::{Reference, ReferenceProblem, SCHEME};

/// Defaults inside defaults, `${A:-${B:-c}}`: deeper than this is a mistake.
const MAX_DEPTH: usize = 8;

/// The longest value variables can add up to. Ten lines that
/// each repeat the one above ten times would fill the memory; no system
/// starts a program with a variable this long anyway.
const MAX_LENGTH: usize = 1 << 20;

/// A character of a value, and whether it was written to be taken as is
/// (`\$`, or anything between single quotes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Letter {
    pub char: char,
    pub is_literal: bool,
}

impl Letter {
    fn is(self, wanted: char) -> bool {
        self.char == wanted && !self.is_literal
    }
}

/// A value that holds at least one `${…}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Template {
    /// The value as the file has it: what can be shown, since the file
    /// holds no secret.
    pub written: String,
    pieces: Vec<Piece>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Piece {
    Text(String),
    Variable {
        name: String,
        default: Option<Vec<Piece>>,
    },
}

/// What is wrong with a `${…}`, before looking for its value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemplateProblem {
    /// No `}`.
    Unclosed,
    /// Neither `${NAME}` nor `${NAME:-default}`.
    Unsupported,
    TooDeep,
    /// After the `?` or the `#` of a reference: only the name of the entry
    /// can depend on a variable.
    AfterEntryName,
}

/// Where a value comes from, the most private last. What is made of
/// several values is as private as the most private of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Origin {
    /// Written in the file: anybody who has the project can read it.
    File,
    /// The environment may hold secrets too: not shown.
    Environment,
    /// Decrypted from the store.
    Store,
}

/// A variable whose value is known.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Known {
    pub value: Zeroizing<String>,
    pub origin: Origin,
}

/// Why a value could not be made. Names variables, never what they hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExpandError {
    /// Set neither above nor in the environment.
    Missing(String),
    /// A key file (`?file`): its path is only known once the program starts.
    KeyFile(String),
    /// A secret, in the name of an entry: names are shown and written down.
    SecretInName(String),
    TooLong,
    /// The entry it names cannot exist.
    BadReference(ReferenceProblem),
}

/// The variables a line can use.
pub struct Scope<E> {
    above: HashMap<String, Option<Known>>,
    environment: E,
}

impl<E: Fn(&str) -> Option<String>> Scope<E> {
    pub fn new(environment: E) -> Self {
        Self {
            above: HashMap::new(),
            environment,
        }
    }

    /// Notes the value of a line, for the lines under it.
    pub fn set(&mut self, name: &str, known: Known) {
        self.above.insert(name.to_string(), Some(known));
    }

    /// Notes that a line is a key file: it has no value yet.
    pub fn set_key_file(&mut self, name: &str) {
        self.above.insert(name.to_string(), None);
    }

    fn get(&self, name: &str) -> Result<Option<Known>, ExpandError> {
        match self.above.get(name) {
            Some(Some(known)) => Ok(Some(known.clone())),
            Some(None) => Err(ExpandError::KeyFile(name.to_string())),
            None => Ok((self.environment)(name).map(|value| Known {
                value: Zeroizing::new(value),
                origin: Origin::Environment,
            })),
        }
    }
}

impl Template {
    /// Reads the letters of a value. `Ok(None)` when it holds no `${…}`:
    /// it is then an ordinary value. The error names the variable.
    pub(crate) fn parse(
        written: &str,
        letters: &[Letter],
    ) -> Result<Option<Self>, (String, TemplateProblem)> {
        let mut at = 0;
        let pieces = read_pieces(letters, &mut at, None, 0)?;
        if !pieces
            .iter()
            .any(|piece| matches!(piece, Piece::Variable { .. }))
        {
            return Ok(None);
        }
        Ok(Some(Self {
            written: written.to_string(),
            pieces,
        }))
    }

    /// True for `chjave://mindlet/${STAGE}/stripe`: what the variables
    /// make is the name of an entry, not the value. Only when the file says
    /// so itself: a variable that holds `chjave://…` is just that text.
    pub fn is_reference(&self) -> bool {
        matches!(self.pieces.first(), Some(Piece::Text(text)) if text.starts_with(SCHEME))
    }

    /// The `?file` and `#part` that end a reference: they can be checked
    /// before any variable is known. A variable among them is an error,
    /// and its name is given.
    pub(crate) fn reference_end(&self) -> Result<String, String> {
        let mut end: Option<String> = None;
        for piece in &self.pieces {
            match (piece, &mut end) {
                (Piece::Text(text), Some(end)) => end.push_str(text),
                (Piece::Text(text), None) => {
                    end = text.find(['?', '#']).map(|start| text[start..].to_string());
                }
                (Piece::Variable { name, .. }, Some(_)) => return Err(name.clone()),
                (Piece::Variable { .. }, None) => {}
            }
        }
        Ok(end.unwrap_or_default())
    }

    /// The value, with what `scope` knows.
    pub fn value<E: Fn(&str) -> Option<String>>(
        &self,
        scope: &Scope<E>,
    ) -> Result<Known, ExpandError> {
        let mut found = Found::default();
        found.gather(&self.pieces, scope)?;
        Ok(Known {
            value: found.joined(),
            origin: found.origin,
        })
    }

    /// The entry a reference names, with what `scope` knows.
    pub fn reference<E: Fn(&str) -> Option<String>>(
        &self,
        scope: &Scope<E>,
    ) -> Result<Reference, ExpandError> {
        let mut text = String::new();
        for piece in &self.pieces {
            if let Piece::Text(written) = piece {
                text.push_str(written);
                continue;
            }
            let mut found = Found::default();
            found.gather(std::slice::from_ref(piece), scope)?;
            if let Some(secret) = found.secret {
                return Err(ExpandError::SecretInName(secret));
            }
            // A name, as it is: its `#` or `?` would otherwise be read as
            // the end of the entry.
            text.push_str(
                &found
                    .joined()
                    .replace('%', "%25")
                    .replace('#', "%23")
                    .replace('?', "%3F"),
            );
        }
        match Reference::parse(&text) {
            Some(Ok(reference)) => Ok(reference),
            Some(Err(problem)) => Err(ExpandError::BadReference(problem)),
            None => Err(ExpandError::BadReference(ReferenceProblem::BadPath)),
        }
    }
}

/// What the pieces of a value stand for, in order.
struct Found {
    parts: Vec<Zeroizing<String>>,
    length: usize,
    origin: Origin,
    /// The first variable among them that holds a secret of the store.
    secret: Option<String>,
}

impl Default for Found {
    fn default() -> Self {
        Self {
            parts: Vec::new(),
            length: 0,
            origin: Origin::File,
            secret: None,
        }
    }
}

impl Found {
    fn gather<E: Fn(&str) -> Option<String>>(
        &mut self,
        pieces: &[Piece],
        scope: &Scope<E>,
    ) -> Result<(), ExpandError> {
        for piece in pieces {
            let (name, default) = match piece {
                Piece::Text(text) => {
                    self.push(Zeroizing::new(text.clone()))?;
                    continue;
                }
                Piece::Variable { name, default } => (name, default),
            };
            match (scope.get(name)?, default) {
                (Some(known), default) if default.is_none() || !known.value.is_empty() => {
                    if known.origin == Origin::Store && self.secret.is_none() {
                        self.secret = Some(name.clone());
                    }
                    self.origin = self.origin.max(known.origin);
                    self.push(known.value)?;
                }
                (_, Some(default)) => self.gather(default, scope)?,
                (_, None) => return Err(ExpandError::Missing(name.clone())),
            }
        }
        Ok(())
    }

    fn push(&mut self, part: Zeroizing<String>) -> Result<(), ExpandError> {
        self.length += part.len();
        if self.length > MAX_LENGTH {
            return Err(ExpandError::TooLong);
        }
        self.parts.push(part);
        Ok(())
    }

    /// Its full size from the start: growing would leave copies of a
    /// secret in memory.
    fn joined(&self) -> Zeroizing<String> {
        let mut value = Zeroizing::new(String::with_capacity(self.length));
        for part in &self.parts {
            value.push_str(part);
        }
        value
    }
}

/// Reads pieces from `at`. Inside a default, `inside` is the variable it
/// belongs to, and the `}` that closes it is where reading stops.
fn read_pieces(
    letters: &[Letter],
    at: &mut usize,
    inside: Option<&str>,
    depth: usize,
) -> Result<Vec<Piece>, (String, TemplateProblem)> {
    let mut pieces = Vec::new();
    let mut text = String::new();
    while let Some(&letter) = letters.get(*at) {
        if inside.is_some() && letter.is('}') {
            if !text.is_empty() {
                pieces.push(Piece::Text(text));
            }
            return Ok(pieces);
        }
        if !starts_variable(&letters[*at..]) {
            text.push(letter.char);
            *at += 1;
            continue;
        }
        *at += 2;
        let mut name = String::new();
        while let Some(letter) = letters.get(*at)
            && is_name_letter(letter.char)
        {
            name.push(letter.char);
            *at += 1;
        }
        let default = match &letters[*at..] {
            [] => return Err((name, TemplateProblem::Unclosed)),
            [close, ..] if close.is('}') => None,
            [colon, dash, ..] if colon.is(':') && dash.is('-') => {
                if depth == MAX_DEPTH {
                    return Err((name, TemplateProblem::TooDeep));
                }
                *at += 2;
                Some(read_pieces(letters, at, Some(&name), depth + 1)?)
            }
            _ => return Err((name, TemplateProblem::Unsupported)),
        };
        // The `}`.
        *at += 1;
        if !text.is_empty() {
            pieces.push(Piece::Text(std::mem::take(&mut text)));
        }
        pieces.push(Piece::Variable { name, default });
    }
    if let Some(name) = inside {
        return Err((name.to_string(), TemplateProblem::Unclosed));
    }
    if !text.is_empty() {
        pieces.push(Piece::Text(text));
    }
    Ok(pieces)
}

/// `${` then a letter a name can start with. Anything else is text, as it
/// was before variables existed.
pub(crate) fn starts_variable(letters: &[Letter]) -> bool {
    matches!(letters, [dollar, open, first, ..]
        if dollar.is('$') && open.is('{') && is_name_start(first.char))
}

fn is_name_start(char: char) -> bool {
    char.is_ascii_alphabetic() || char == '_'
}

fn is_name_letter(char: char) -> bool {
    is_name_start(char) || char.is_ascii_digit()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dev::{Binding, EnvFileError, EnvFileProblem, Part, Value, parse_env_file};

    /// The values of a file, as `chjave run` makes them, with `secrets` in
    /// place of the store: the path of an entry, and what it holds.
    fn read(
        file: &str,
        environment: &[(&str, &str)],
        secrets: &[(&str, &str)],
    ) -> Result<Vec<(String, Known)>, ExpandError> {
        let find = |list: &[(&str, &str)], name: &str| {
            list.iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| value.to_string())
        };
        let mut scope = Scope::new(|name: &str| find(environment, name));
        let mut values = Vec::new();
        for Binding { name, value, .. } in parse_env_file(file).unwrap() {
            let known = match value {
                Value::Plain(text) => Known {
                    value: Zeroizing::new(text),
                    origin: Origin::File,
                },
                Value::Template(template) if !template.is_reference() => template.value(&scope)?,
                other => {
                    let reference = match other {
                        Value::Template(template) => template.reference(&scope)?,
                        Value::Secret(reference) => reference,
                        Value::Plain(_) => unreachable!(),
                    };
                    if reference.file.is_some() {
                        scope.set_key_file(&name);
                        continue;
                    }
                    Known {
                        value: Zeroizing::new(find(secrets, &reference.path).expect("an entry")),
                        origin: Origin::Store,
                    }
                }
            };
            scope.set(&name, known.clone());
            values.push((name, known));
        }
        Ok(values)
    }

    /// The last value of a file that only uses `environment`.
    fn last(file: &str, environment: &[(&str, &str)]) -> Result<String, ExpandError> {
        read(file, environment, &[]).map(|values| values.last().unwrap().1.value.to_string())
    }

    fn problem(line: &str) -> EnvFileProblem {
        let EnvFileError { problem, .. } = parse_env_file(line).unwrap_err();
        problem
    }

    #[test]
    fn the_lines_above_come_before_the_environment() {
        let around = [("HOST", "outside"), ("HOME", "/Users/ada")];
        assert_eq!(
            last("URL=http://${HOST}/", &around).unwrap(),
            "http://outside/"
        );
        assert_eq!(
            last("HOST=above\nURL=http://${HOST}:80/", &around).unwrap(),
            "http://above:80/"
        );
        // Below is not above: the environment answers.
        let values = read("URL=${HOST}\nHOST=below", &around, &[]).unwrap();
        assert_eq!(values[0].1.value.as_str(), "outside");
        // A variable can be made of its own value outside.
        assert_eq!(
            last("HOME=${HOME}/project", &around).unwrap(),
            "/Users/ada/project"
        );
        assert_eq!(
            last("A=\"${HOST} ${HOST}\"", &around).unwrap(),
            "outside outside"
        );
    }

    #[test]
    fn a_default_stands_in_for_nothing_and_for_empty() {
        assert_eq!(last("A=${B:-dev}", &[]).unwrap(), "dev");
        assert_eq!(last("A=${B:-dev}", &[("B", "")]).unwrap(), "dev");
        assert_eq!(last("A=${B:-dev}", &[("B", "prod")]).unwrap(), "prod");
        assert_eq!(last("A=${B:-}", &[]).unwrap(), "");
        assert_eq!(last("A=${B:-${C:-c}}/x", &[]).unwrap(), "c/x");
        assert_eq!(last("A=${B:-${C}}", &[("C", "from c")]).unwrap(), "from c");
        assert_eq!(last("A=\"${B:-{\\}}\"", &[]).unwrap(), "{}");
        // Set but empty, without a default: empty, not an error.
        assert_eq!(last("A=[${B}]", &[("B", "")]).unwrap(), "[]");
    }

    #[test]
    fn a_missing_variable_is_named() {
        let missing = |name: &str| Err(ExpandError::Missing(name.into()));
        assert_eq!(last("A=${NOPE}", &[]), missing("NOPE"));
        assert_eq!(last("A=${B:-${NOPE}}", &[]), missing("NOPE"));
        // What would be a loop is a variable not known yet.
        assert_eq!(last("A=${B}\nB=${A}", &[]), missing("B"));
        assert_eq!(last("A=${A}", &[]), missing("A"));
    }

    #[test]
    fn everything_else_keeps_its_letters() {
        for text in [
            "$HOME",
            "$",
            "a$",
            "$$",
            "$5.00",
            "${",
            "${}",
            "${1}",
            "${ HOME }",
            "${{ github.ref }}",
            "$(touch pwned)",
            "`touch pwned`",
            "${!HOME}",
            "${#HOME}",
            "$((1+1))",
            r"C:\new\$x",
            r"\${1}",
        ] {
            let parsed = parse_env_file(&format!("A={text}")).unwrap();
            assert_eq!(parsed[0].value, Value::Plain(text.into()), "{text}");
        }
        // Three ways to write the text `${HOME}` itself.
        for line in ["A='${HOME}'", r#"A="\${HOME}""#, r"A=\${HOME}"] {
            let parsed = parse_env_file(line).unwrap();
            assert_eq!(parsed[0].value, Value::Plain("${HOME}".into()), "{line}");
        }
        assert_eq!(last(r"A=\${B}-${B}", &[("B", "b")]).unwrap(), "${B}-b");
        // A comment is cut first.
        assert_eq!(last("A=${B} # not ${C}", &[("B", "b")]).unwrap(), "b");
    }

    #[test]
    fn what_a_variable_holds_is_never_read_again() {
        let hostile = "${HOME} $(touch pwned) `touch pwned` \\ \" ' # \n chjave://mindlet/other";
        let around = [("X", hostile), ("HOME", "/Users/ada")];
        assert_eq!(last("A=${X}", &around).unwrap(), hostile);
        assert_eq!(
            last("A=${X}\nB=<${A}>", &around).unwrap(),
            format!("<{hostile}>")
        );
        // A reference is one only when the file writes it.
        let values = read("A=${X}", &[("X", "chjave://mindlet/other")], &[]).unwrap();
        assert_eq!(values[0].1.value.as_str(), "chjave://mindlet/other");
    }

    #[test]
    fn a_wrong_form_is_refused_and_named() {
        let bad = |variable: &str, problem| EnvFileProblem::BadVariable {
            name: "A".into(),
            variable: variable.into(),
            problem,
        };
        for line in [
            "A=${B",
            "A=${B:-x",
            "A=${B:-${C}",
            "A=${B:-a #b}",
            r#"A="${B:-"x"}""#,
        ] {
            assert_eq!(problem(line), bad("B", TemplateProblem::Unclosed), "{line}");
        }
        for line in [
            "A=${B:?set me}",
            "A=${B-x}",
            "A=${B%/*}",
            "A=${B:+x}",
            "A=${B c}",
        ] {
            assert_eq!(
                problem(line),
                bad("B", TemplateProblem::Unsupported),
                "{line}"
            );
        }
        let deep = format!("A={}x{}", "${B:-".repeat(5000), "}".repeat(5000));
        assert_eq!(problem(&deep), bad("B", TemplateProblem::TooDeep));
    }

    #[test]
    fn values_that_multiply_stop() {
        let mut file = format!("V0={}\n", "x".repeat(1000));
        for line in 1..30 {
            file += &format!("V{line}={}\n", format!("${{V{}}}", line - 1).repeat(10));
        }
        assert_eq!(read(&file, &[], &[]), Err(ExpandError::TooLong));
    }

    #[test]
    fn a_value_is_as_private_as_what_it_is_made_of() {
        let values = read(
            "HOST=localhost\n\
             PASSWORD=chjave://aurore/dev/postgres\n\
             PLACE=${HOST}/app\n\
             URL=postgres://app:${PASSWORD}@${PLACE}\n\
             AGAIN=${URL}\n\
             LOGS=${HOME}/logs\n",
            &[("HOME", "/Users/ada")],
            &[("aurore/dev/postgres", "p${HOST}w")],
        )
        .unwrap();
        let origins: Vec<Origin> = values.iter().map(|(_, known)| known.origin).collect();
        use Origin::{Environment, File, Store};
        assert_eq!(origins, [File, Store, File, Store, Store, Environment]);
        assert_eq!(
            values[4].1.value.as_str(),
            "postgres://app:p${HOST}w@localhost/app"
        );
    }

    #[test]
    fn a_variable_can_name_an_entry() {
        let reference = |file: &str, environment: &[(&str, &str)]| {
            let bindings = parse_env_file(file).unwrap();
            let Value::Template(template) = &bindings.last().unwrap().value else {
                panic!("no variable in {file}");
            };
            assert!(template.is_reference());
            template.reference(&Scope::new(|name: &str| {
                environment
                    .iter()
                    .find(|(key, _)| *key == name)
                    .map(|(_, value)| value.to_string())
            }))
        };
        let line = "KEY=chjave://aurore/${STAGE:-dev}/stripe#username";
        let found = reference(line, &[]).unwrap();
        assert_eq!(
            (found.path.as_str(), found.part),
            ("aurore/dev/stripe", Part::Username)
        );
        assert_eq!(
            reference(line, &[("STAGE", "prod")]).unwrap().path,
            "aurore/prod/stripe"
        );
        // A name, whatever is in it: it cannot change what is asked for.
        let found = reference(line, &[("STAGE", "a?file#all%2F")]).unwrap();
        assert_eq!(found.path, "aurore/a?file#all%2F/stripe");
        assert_eq!((found.part, found.file), (Part::Username, None));
        assert_eq!(
            reference(line, &[("STAGE", "..")]),
            Err(ExpandError::BadReference(ReferenceProblem::BadPath))
        );

        // What does not depend on a variable is checked at once.
        assert_eq!(
            problem("A=chjave://aurore/${STAGE}/x#nope"),
            EnvFileProblem::BadReference {
                name: "A".into(),
                problem: ReferenceProblem::UnknownPart("nope".into())
            }
        );
        assert_eq!(
            problem("A=chjave://aurore/x?file=${NAME}"),
            EnvFileProblem::BadVariable {
                name: "A".into(),
                variable: "NAME".into(),
                problem: TemplateProblem::AfterEntryName
            }
        );
    }

    #[test]
    fn a_secret_never_becomes_a_name_nor_a_key_file_a_value() {
        let secrets = [("aurore/dev/a", "s3cret")];
        assert_eq!(
            read(
                "A=chjave://aurore/dev/a\nB=chjave://x/${N:-${A}}",
                &[],
                &secrets
            ),
            Err(ExpandError::SecretInName("A".into()))
        );
        assert_eq!(
            read("K=chjave://aurore/dev/a?file\nB=--key=${K}", &[], &secrets),
            Err(ExpandError::KeyFile("K".into()))
        );
    }
}
