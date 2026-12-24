//! The five questions of `chjave add`, without the terminal.
//!
//! All five are visible from the start: one knows where one is and what
//! is left. This file holds what was answered so far, what each key does,
//! and the lines to show. The terminal is in `ask.rs`; nothing here reads
//! a key or writes a character, so everything is tested.

use chjave_core::generate::{Generated, Recipe, estimate_entropy, generate};
use chjave_core::otp::{self, Totp};
use chjave_core::secret::Secret;
use unicode_width::UnicodeWidthStr;

use crate::commands::{DOT, MASK};
use crate::messages::Messages;
use crate::picker::view::keys_line;
use crate::style::{Line, Role, pad_right};

/// The width of the column of labels.
const LABELS: usize = 15;
/// Where an answer starts: the badge, a space, the label.
const ANSWER_COLUMN: usize = 4 + LABELS;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Path,
    Username,
    Url,
    Password,
    Otp,
}

const STEPS: [Step; 5] = [
    Step::Path,
    Step::Username,
    Step::Url,
    Step::Password,
    Step::Otp,
];

/// A key, as the form understands it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Key {
    Enter,
    Tab,
    Up,
    Down,
    Esc,
    /// ctrl-s: save now. Only the card of `chjave edit` has it.
    Save,
    /// ctrl-c.
    Interrupt,
    Backspace,
    /// ctrl-u: empty the answer.
    Clear,
    /// A character typed, or a text pasted.
    Text(String),
}

/// Where the form stands after a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Progress {
    Continue,
    Done,
    Cancelled,
    Interrupted,
}

/// What the form needs to know about the store, asked through a trait so
/// that the tests can answer without a store.
pub trait Knowledge {
    /// Why `path` cannot be the name of a new entry, if it cannot.
    fn refuse_path(&mut self, path: &str) -> Option<String>;
    /// Who an entry at `path` would be shared with, as a sentence.
    fn sharing(&mut self, path: &str) -> Option<String>;
}

pub struct Form {
    step: usize,
    pub path: String,
    pub username: String,
    pub url: String,
    generated: Generated,
    /// A password the person typed instead of the generated one.
    typed: Option<String>,
    /// True while the person is typing a password, after `s`.
    typing: bool,
    /// The `otpauth://` address pasted, or the secret alone, made into an
    /// address. Never shown again.
    otp_uri: String,
    /// Why the last answer was refused. Shown under the question.
    problem: Option<String>,
    recipe: Recipe,
    /// The folders of the store, each ending with `/`, for `tab`.
    folders: Vec<String>,
}

impl Form {
    pub fn new(recipe: Recipe, mut folders: Vec<String>) -> Self {
        folders.sort();
        folders.dedup();
        Self {
            step: 0,
            path: String::new(),
            username: String::new(),
            url: String::new(),
            generated: generate(&recipe),
            typed: None,
            typing: false,
            otp_uri: String::new(),
            problem: None,
            recipe,
            folders,
        }
    }

    pub fn step(&self) -> Step {
        STEPS[self.step.min(STEPS.len() - 1)]
    }

    /// The entry as answered. Call it once the form is done.
    pub fn secret(&self) -> Secret {
        let filled = |value: &str| Some(value.trim().to_string()).filter(|value| !value.is_empty());
        Secret {
            password: self
                .typed
                .clone()
                .unwrap_or_else(|| self.generated.password.clone()),
            username: filled(&self.username),
            url: filled(&self.url),
            otp_uri: filled(&self.otp_uri),
            env: None,
            expires: None,
            notes: String::new(),
        }
    }

    /// Applies a key.
    pub fn press(&mut self, key: Key, m: &Messages, knowledge: &mut dyn Knowledge) -> Progress {
        self.problem = None;
        match key {
            Key::Esc => return Progress::Cancelled,
            Key::Interrupt => return Progress::Interrupted,
            Key::Up if self.typing => {
                // Back to the generated password.
                self.typing = false;
                self.typed = None;
            }
            Key::Up => self.step = self.step.saturating_sub(1),
            Key::Enter => return self.confirm(m, knowledge),
            Key::Tab => {
                if self.step() == Step::Path
                    && let Some(rest) = self.completion()
                {
                    self.path.push_str(&rest);
                }
            }
            Key::Backspace => {
                if let Some(answer) = self.answer_mut() {
                    answer.pop();
                }
            }
            Key::Clear => {
                if let Some(answer) = self.answer_mut() {
                    answer.clear();
                }
            }
            Key::Text(text) => self.insert(&text),
            Key::Down | Key::Save => {}
        }
        Progress::Continue
    }

    /// `↵`: checks the answer, then moves to the next question.
    fn confirm(&mut self, m: &Messages, knowledge: &mut dyn Knowledge) -> Progress {
        match self.step() {
            Step::Path => {
                self.path = self.path.trim().to_string();
                if self.path.is_empty() {
                    self.problem = Some(m.add_path_needed());
                    return Progress::Continue;
                }
                if let Some(reason) = knowledge.refuse_path(&self.path) {
                    self.problem = Some(reason);
                    return Progress::Continue;
                }
            }
            Step::Username | Step::Url => {}
            Step::Password => {
                if self.typing {
                    self.typing = false;
                    // An empty answer means "keep the generated one".
                    if self.typed.as_deref().is_some_and(str::is_empty) {
                        self.typed = None;
                        return Progress::Continue;
                    }
                }
            }
            Step::Otp => {
                self.otp_uri = self.otp_uri.trim().to_string();
                if !self.otp_uri.is_empty() {
                    // The secret alone is named after the entry.
                    let name = self.path.rsplit('/').next().unwrap_or_default();
                    match otp::address(&self.otp_uri, name) {
                        Ok(address) => self.otp_uri = address,
                        Err(_) => {
                            self.otp_uri.clear();
                            self.problem = Some(m.add_otp_invalid());
                            return Progress::Continue;
                        }
                    }
                }
                return Progress::Done;
            }
        }
        self.step += 1;
        Progress::Continue
    }

    fn insert(&mut self, text: &str) {
        // A pasted line break is not part of an answer.
        let text: String = text.chars().filter(|c| !c.is_control()).collect();
        if self.step() == Step::Password && !self.typing {
            // Not typing yet: the letters are commands.
            match text.as_str() {
                "s" => {
                    self.typing = true;
                    self.typed = Some(String::new());
                }
                "g" => {
                    self.generated = generate(&self.recipe);
                    self.typed = None;
                }
                _ => {}
            }
            return;
        }
        if let Some(answer) = self.answer_mut() {
            answer.push_str(&text);
        }
    }

    /// The text the keyboard is editing now, if any.
    fn answer_mut(&mut self) -> Option<&mut String> {
        match self.step() {
            Step::Path => Some(&mut self.path),
            Step::Username => Some(&mut self.username),
            Step::Url => Some(&mut self.url),
            Step::Password if self.typing => self.typed.as_mut(),
            Step::Password => None,
            Step::Otp => Some(&mut self.otp_uri),
        }
    }

    /// What `tab` would add to the path: the rest of the first folder that
    /// starts with what is typed.
    fn completion(&self) -> Option<String> {
        if self.path.is_empty() {
            return None;
        }
        self.folders
            .iter()
            .find(|folder| folder.starts_with(&self.path) && folder.len() > self.path.len())
            .map(|folder| folder[self.path.len()..].to_string())
    }

    /// The lines to show, and where the text cursor goes (row, column),
    /// when a question is waiting for text.
    pub fn lines(
        &self,
        m: &Messages,
        knowledge: &mut dyn Knowledge,
        done: bool,
    ) -> (Vec<Line>, Option<(usize, usize)>) {
        let mut lines = vec![Line::new().strong(m.add_title()), Line::new()];
        let mut cursor = None;

        for (index, step) in STEPS.into_iter().enumerate() {
            let label = pad_right(m.add_label(step), LABELS);
            if done || index < self.step {
                lines.push(Line::mark("✓").dim(label).join(self.answered(m, step)));
            } else if index == self.step {
                let (answer, typed_width) = self.asking(m, step);
                if let Some(width) = typed_width {
                    cursor = Some((lines.len(), ANSWER_COLUMN + width));
                }
                lines.push(
                    Line::new()
                        .push(Role::Good, " ? ")
                        .text(" ")
                        .dim(label)
                        .join(answer),
                );
                let under = " ".repeat(LABELS);
                if let Some(problem) = &self.problem {
                    lines.push(Line::more().text(under).strong(problem.as_str()));
                } else if step == Step::Path
                    && let Some(note) = knowledge.sharing(&self.path)
                {
                    lines.push(Line::more().text(under).dim(note));
                }
            } else {
                lines.push(Line::more().dim(m.add_label(step)));
            }
        }

        if !done {
            lines.push(Line::new());
            lines.push(keys_line(&self.keys(m)));
        }
        (lines, cursor)
    }

    /// The answer of a question already passed.
    fn answered(&self, m: &Messages, step: Step) -> Line {
        let or_nothing = |value: &str| {
            if value.is_empty() {
                Line::new().dim("—")
            } else {
                Line::new().text(value)
            }
        };
        match step {
            Step::Path => or_nothing(&self.path),
            Step::Username => or_nothing(&self.username),
            Step::Url => or_nothing(&self.url),
            Step::Password => self.password_summary(m),
            Step::Otp => otp_summary(m, &self.otp_uri).unwrap_or_else(|| Line::new().dim("—")),
        }
    }

    /// "generated · 20 characters · 131 bits", or what is known of a
    /// password that was typed.
    fn password_summary(&self, m: &Messages) -> Line {
        match &self.typed {
            Some(typed) if !self.typing => typed_summary(m, typed),
            _ => generated_summary(m, &self.generated, &self.recipe),
        }
    }

    /// The question being asked: what to show after its label, and how
    /// wide the typed part is when the cursor must sit after it.
    fn asking(&self, m: &Messages, step: Step) -> (Line, Option<usize>) {
        // A greyed invitation after the cursor, while nothing is typed.
        let invite = |text: String| Line::new().text(" ").dim(text);
        let hidden = |secret: &str, invitation: String| {
            if secret.is_empty() {
                (invite(invitation), Some(0))
            } else {
                // A secret is never echoed: a mask of fixed width instead.
                (Line::new().text(MASK), Some(MASK.width()))
            }
        };
        match step {
            Step::Path => {
                let ghost = self.completion().unwrap_or_default();
                let line = if self.path.is_empty() {
                    invite(m.add_path_example())
                } else {
                    Line::new().text(self.path.as_str()).dim(ghost)
                };
                (line, Some(self.path.width()))
            }
            Step::Username | Step::Url => {
                let value = if step == Step::Username {
                    &self.username
                } else {
                    &self.url
                };
                let line = if value.is_empty() {
                    invite(m.add_optional())
                } else {
                    Line::new().text(value.as_str())
                };
                (line, Some(value.width()))
            }
            Step::Password if self.typing => {
                hidden(self.typed.as_deref().unwrap_or_default(), m.add_type_it())
            }
            Step::Password => (self.password_summary(m), None),
            Step::Otp => hidden(&self.otp_uri, m.add_paste_otp()),
        }
    }

    /// The keys that do something on the current question.
    fn keys<'a>(&self, m: &'a Messages) -> Vec<(&'a str, &'a str)> {
        let mut keys = vec![("↵", m.key_next())];
        match self.step() {
            Step::Path => keys.push(("tab", m.key_complete())),
            Step::Password if !self.typing => {
                keys.push(("s", m.key_type()));
                keys.push(("g", m.key_regenerate()));
            }
            Step::Otp => keys[0] = ("↵", m.key_save()),
            _ => {}
        }
        if self.step > 0 {
            keys.push(("↑", m.key_back()));
        }
        keys.push(("esc", m.key_cancel()));
        keys
    }
}

/// "recognised · GitHub · 6 digits, every 30 s": what the address says,
/// never the address itself. None when it is not one.
pub fn otp_summary(m: &Messages, address: &str) -> Option<Line> {
    let totp = Totp::from_uri(address).ok()?;
    let code = totp.code_at(0);
    let mut details = String::new();
    if let Some(issuer) = &totp.issuer {
        details.push_str(&format!("{DOT}{issuer}"));
    }
    details.push_str(&format!(
        "{DOT}{}",
        m.add_otp_shape(code.code.len(), code.period)
    ));
    Some(Line::new().text(m.add_recognised()).dim(details))
}

/// "generated · 20 characters · 131 bits".
pub fn generated_summary(m: &Messages, generated: &Generated, recipe: &Recipe) -> Line {
    let length = generated.password.chars().count();
    let size = match recipe {
        Recipe::Pin { .. } => m.digits(length),
        Recipe::Random { .. } => m.characters(length),
    };
    Line::new().text(m.add_generated()).dim(format!(
        "{DOT}{size}{DOT}{}",
        m.bits(generated.entropy_bits)
    ))
}

/// "typed · 12 characters · about 60 bits".
pub fn typed_summary(m: &Messages, typed: &str) -> Line {
    Line::new().text(m.add_typed()).dim(format!(
        "{DOT}{}{DOT}{}",
        m.characters(typed.chars().count()),
        m.about_bits(estimate_entropy(typed))
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Lang;

    /// A store with one entry and one shared folder.
    struct Fake;

    impl Knowledge for Fake {
        fn refuse_path(&mut self, path: &str) -> Option<String> {
            (path == "mindlet/github").then(|| "mindlet/github existe déjà.".to_string())
        }

        fn sharing(&mut self, path: &str) -> Option<String> {
            path.starts_with("mindlet/")
                .then(|| "mindlet/ est partagé avec Anthony".to_string())
        }
    }

    const OTP: &str = "otpauth://totp/Sentry:contact?secret=JBSWY3DPEHPK3PXP&issuer=Sentry";

    fn form() -> Form {
        Form::new(
            Recipe::default(),
            vec!["mindlet/".to_string(), "banque/".to_string()],
        )
    }

    fn m() -> Messages {
        Messages::new(Lang::Fr)
    }

    fn type_text(form: &mut Form, text: &str) {
        for character in text.chars() {
            form.press(Key::Text(character.to_string()), &m(), &mut Fake);
        }
    }

    fn plain(form: &Form, done: bool) -> Vec<String> {
        form.lines(&m(), &mut Fake, done)
            .0
            .iter()
            .map(Line::plain)
            .collect()
    }

    #[test]
    fn shows_the_five_questions_from_the_start() {
        let mut form = form();
        type_text(&mut form, "mi");
        let (lines, cursor) = form.lines(&m(), &mut Fake, false);
        let text: Vec<String> = lines.iter().map(Line::plain).collect();
        assert_eq!(
            text,
            [
                "Nouvelle entrée",
                "",
                " ?  chemin         mindlet/",
                "    identifiant",
                "    site web",
                "    mot de passe",
                "    code 2fa",
                "",
                "  ↵ suivant   tab compléter   esc annuler",
            ]
        );
        // "mi" is typed, "ndlet/" is the greyed completion after the cursor.
        assert_eq!(cursor, Some((2, 21)));
        assert_eq!(lines[2].spans.last().unwrap().text, "ndlet/");
        assert_eq!(lines[2].spans.last().unwrap().role, Role::Dim);
    }

    #[test]
    fn tab_completes_and_the_line_below_says_who_will_read() {
        let mut form = form();
        type_text(&mut form, "mi");
        form.press(Key::Tab, &m(), &mut Fake);
        assert_eq!(form.path, "mindlet/");
        assert_eq!(
            plain(&form, false)[3],
            "                   mindlet/ est partagé avec Anthony"
        );
    }

    #[test]
    fn refuses_a_name_that_is_taken_and_says_why() {
        let mut form = form();
        type_text(&mut form, "mindlet/github");
        assert_eq!(form.press(Key::Enter, &m(), &mut Fake), Progress::Continue);
        assert_eq!(form.step(), Step::Path);
        assert_eq!(
            plain(&form, false)[3],
            "                   mindlet/github existe déjà."
        );
    }

    #[test]
    fn goes_through_to_the_end_as_in_the_mockup() {
        let mut form = form();
        type_text(&mut form, "mindlet/sentry");
        form.press(Key::Enter, &m(), &mut Fake);
        type_text(&mut form, "contact@exemple.fr");
        form.press(Key::Enter, &m(), &mut Fake);
        type_text(&mut form, "sentry.io");
        form.press(Key::Enter, &m(), &mut Fake);
        assert_eq!(form.step(), Step::Password);
        // The password is generated unless told otherwise.
        form.press(Key::Enter, &m(), &mut Fake);
        form.press(Key::Text(OTP.to_string()), &m(), &mut Fake);
        // The address pasted is masked at once.
        assert!(plain(&form, false)[6].ends_with(MASK));
        assert_eq!(form.press(Key::Enter, &m(), &mut Fake), Progress::Done);

        assert_eq!(
            plain(&form, true),
            [
                "Nouvelle entrée",
                "",
                " ✓  chemin         mindlet/sentry",
                " ✓  identifiant    contact@exemple.fr",
                " ✓  site web       sentry.io",
                " ✓  mot de passe   généré · 20 caractères · 131 bits",
                " ✓  code 2fa       reconnu · Sentry · 6 chiffres, toutes les 30 s",
            ]
        );
        let secret = form.secret();
        assert_eq!(secret.password.chars().count(), 20);
        assert_eq!(secret.username.as_deref(), Some("contact@exemple.fr"));
        assert_eq!(secret.url.as_deref(), Some("sentry.io"));
        assert_eq!(secret.otp_uri.as_deref(), Some(OTP));
    }

    #[test]
    fn the_otp_address_never_appears_on_screen() {
        let mut form = form();
        type_text(&mut form, "a");
        for _ in 0..4 {
            form.press(Key::Enter, &m(), &mut Fake);
        }
        form.press(Key::Text(OTP.to_string()), &m(), &mut Fake);
        for done in [false, true] {
            let screen = plain(&form, done).join("\n");
            assert!(!screen.contains("JBSWY3DPEHPK3PXP"), "{screen}");
            assert!(!screen.contains("otpauth://totp"), "{screen}");
        }
    }

    #[test]
    fn a_wrong_otp_address_is_refused_and_forgotten() {
        let mut form = form();
        type_text(&mut form, "a");
        for _ in 0..4 {
            form.press(Key::Enter, &m(), &mut Fake);
        }
        type_text(&mut form, "not an address");
        assert_eq!(form.press(Key::Enter, &m(), &mut Fake), Progress::Continue);
        assert_eq!(form.step(), Step::Otp);
        assert!(form.secret().otp_uri.is_none());
        // An empty answer skips the question.
        assert_eq!(form.press(Key::Enter, &m(), &mut Fake), Progress::Done);
    }

    #[test]
    fn s_types_a_password_without_echo_and_g_makes_another() {
        let mut form = form();
        type_text(&mut form, "a");
        for _ in 0..3 {
            form.press(Key::Enter, &m(), &mut Fake);
        }
        let first = form.secret().password.clone();
        type_text(&mut form, "g");
        assert_ne!(form.secret().password, first);

        type_text(&mut form, "s");
        type_text(&mut form, "hunter2");
        let screen = plain(&form, false).join("\n");
        assert!(!screen.contains("hunter2"), "{screen}");
        assert!(screen.contains(MASK));
        form.press(Key::Enter, &m(), &mut Fake);
        assert_eq!(form.step(), Step::Otp);
        assert_eq!(form.secret().password, "hunter2");
        assert!(plain(&form, false)[5].starts_with(" ✓  mot de passe   saisi · 7 caractères"));
    }

    #[test]
    fn up_goes_back_and_esc_cancels() {
        let mut form = form();
        type_text(&mut form, "a");
        form.press(Key::Enter, &m(), &mut Fake);
        assert_eq!(form.step(), Step::Username);
        form.press(Key::Up, &m(), &mut Fake);
        assert_eq!(form.step(), Step::Path);
        assert_eq!(form.press(Key::Esc, &m(), &mut Fake), Progress::Cancelled);
    }

    #[test]
    fn an_empty_path_is_asked_again() {
        let mut form = form();
        assert_eq!(form.press(Key::Enter, &m(), &mut Fake), Progress::Continue);
        assert_eq!(form.step(), Step::Path);
    }

    #[test]
    fn the_secret_alone_becomes_an_address() {
        let mut form = form();
        type_text(&mut form, "digitalocean");
        for _ in 0..4 {
            form.press(Key::Enter, &m(), &mut Fake);
        }
        form.press(
            Key::Text("jbsw y3dp ehpk 3pxp".to_string()),
            &m(),
            &mut Fake,
        );
        assert_eq!(form.press(Key::Enter, &m(), &mut Fake), Progress::Done);
        assert!(plain(&form, true)[6].contains("digitalocean · 6 chiffres"));
        assert_eq!(
            form.secret().otp_uri.as_deref(),
            Some("otpauth://totp/digitalocean?secret=JBSWY3DPEHPK3PXP&issuer=digitalocean")
        );
    }
}
