//! The card of `chjave edit`, without the terminal.
//!
//! Every field an entry can have, one per line, whether it is filled or
//! not. `↑↓` choose one, `↵` types it, `g` generates a password, `⌫` takes
//! the field away. What changed says "not saved yet" until `ctrl-s`: until
//! then nothing is written, and `esc` leaves the entry as it was.
//!
//! The password, the two-factor secret and the notes are never shown. As
//! for `add`, nothing here reads a key or writes a character: it is all
//! tested.

use chjave_core::dev::{Day, is_variable_name};
use chjave_core::generate::{Generated, Recipe, generate};
use chjave_core::otp;
use chjave_core::secret::Secret;
use unicode_width::UnicodeWidthStr;
use zeroize::Zeroizing;

use crate::cli::Field;
use crate::commands::add::ask::Screen;
use crate::commands::add::form::{Key, Progress, generated_summary, otp_summary, typed_summary};
use crate::commands::{DOT, MASK};
use crate::messages::Messages;
use crate::picker::view::keys_line;
use crate::style::{Line, Role, pad_right};

/// The width of the column of labels, as in `show` and `add`.
const LABELS: usize = 15;
/// Where a value starts: the badge, a space, the label.
const VALUE_COLUMN: usize = 4 + LABELS;

const FIELDS: [Field; 7] = [
    Field::Password,
    Field::Username,
    Field::Url,
    Field::Otp,
    Field::Env,
    Field::Expires,
    Field::Notes,
];

pub struct Card<'a> {
    m: &'a Messages,
    path: &'a str,
    readers: String,
    /// The entry as it is in the store.
    old: &'a Secret,
    /// The entry as it will be saved.
    new: Secret,
    row: usize,
    /// What is being typed in the field of `row`, if anything.
    typing: Option<Zeroizing<String>>,
    /// The password `g` made, for as long as it is the one to save.
    generated: Option<Generated>,
    recipe: Recipe,
    /// Why the last value was refused. Shown under the field.
    problem: Option<String>,
}

impl<'a> Card<'a> {
    pub fn new(
        m: &'a Messages,
        path: &'a str,
        readers: &[String],
        old: &'a Secret,
        recipe: Recipe,
    ) -> Self {
        Self {
            m,
            path,
            readers: readers.join(", "),
            old,
            new: old.clone(),
            row: 0,
            typing: None,
            generated: None,
            recipe,
            problem: None,
        }
    }

    /// The entry with its changes. Call it once the card is done.
    pub fn secret(&self) -> Secret {
        self.new.clone()
    }

    fn field(&self) -> Field {
        FIELDS[self.row]
    }

    /// The value of a field that is one line of plain text.
    fn plain_value(&mut self, field: Field) -> Option<&mut Option<String>> {
        match field {
            Field::Username => Some(&mut self.new.username),
            Field::Url => Some(&mut self.new.url),
            Field::Env => Some(&mut self.new.env),
            Field::Expires => Some(&mut self.new.expires),
            Field::Password | Field::Otp | Field::Notes => None,
        }
    }

    /// `↵` on a field: a plain one starts from its value, a hidden one
    /// from nothing, since it cannot be shown to be corrected.
    fn start_typing(&mut self) {
        let field = self.field();
        let start = self
            .plain_value(field)
            .and_then(|value| value.clone())
            .unwrap_or_default();
        self.typing = Some(Zeroizing::new(start));
    }

    /// `↵` while typing: checks the value and keeps it. False when it was
    /// refused: the question stays open.
    fn keep_typed(&mut self) -> bool {
        let Some(typed) = self.typing.take() else {
            return true;
        };
        let field = self.field();
        let value = typed.trim();
        match field {
            // An empty answer keeps what was there: a password is not
            // taken away by mistake.
            Field::Password if typed.is_empty() => {}
            Field::Password => {
                self.new.password = typed.to_string();
                self.generated = None;
            }
            Field::Otp if value.is_empty() => {}
            Field::Otp => {
                // The secret alone is named after the entry.
                let name = self.path.rsplit('/').next().unwrap_or_default();
                match otp::address(value, name) {
                    Ok(address) => self.new.otp_uri = Some(address),
                    Err(_) => {
                        self.problem = Some(self.m.add_otp_invalid());
                        self.typing = Some(Zeroizing::default());
                        return false;
                    }
                }
            }
            // Lines are added to the notes, never put in their place.
            Field::Notes if value.is_empty() => {}
            Field::Notes => {
                if !self.new.notes.is_empty() {
                    self.new.notes.push('\n');
                }
                self.new.notes.push_str(value);
            }
            Field::Env if !value.is_empty() && !is_variable_name(value) => {
                self.problem = Some(self.m.bad_variable_name(value));
            }
            Field::Expires if !value.is_empty() && Day::parse(value).is_none() => {
                self.problem = Some(self.m.bad_day(value));
            }
            Field::Username | Field::Url | Field::Env | Field::Expires => {
                let value = Some(value.to_string()).filter(|value| !value.is_empty());
                if let Some(kept) = self.plain_value(field) {
                    *kept = value;
                }
            }
        }
        if self.problem.is_some() {
            self.typing = Some(typed);
            return false;
        }
        true
    }

    /// `⌫` on a field: takes it away. Not the password: an entry without
    /// one is an entry to delete.
    fn take_away(&mut self) {
        let field = self.field();
        match field {
            Field::Password => {}
            Field::Otp => self.new.otp_uri = None,
            Field::Notes => self.new.notes.clear(),
            _ => {
                if let Some(value) = self.plain_value(field) {
                    *value = None;
                }
            }
        }
    }

    fn insert(&mut self, text: &str) {
        let field = self.field();
        // Pasted notes keep their lines. Anywhere else a line break is not
        // part of the value.
        let text: String = text
            .replace("\r\n", "\n")
            .replace('\r', "\n")
            .chars()
            .filter(|c| !c.is_control() || (field == Field::Notes && *c == '\n'))
            .collect();
        match &mut self.typing {
            Some(typed) => typed.push_str(&text),
            None if text == "g" && field == Field::Password => {
                let generated = generate(&self.recipe);
                self.new.password = generated.password.clone();
                self.generated = Some(generated);
            }
            // Pasting on a field is a way to start typing it. A letter
            // alone is a key that does nothing here.
            None if text.chars().count() > 1 => {
                self.typing = Some(Zeroizing::new(text));
            }
            None => {}
        }
    }

    fn has_changed(&self, field: Field) -> bool {
        self.new.changed_fields(self.old).contains(&field.name())
    }

    /// What a field holds, as it can be shown.
    fn value(&self, field: Field) -> Line {
        let m = self.m;
        let nothing = || Line::new().dim("—");
        let plain = |value: &Option<String>| match value.as_deref() {
            Some(value) if !value.is_empty() => Line::new().text(value),
            _ => nothing(),
        };
        match field {
            Field::Password if self.has_changed(field) => {
                let summary = match &self.generated {
                    Some(generated) => generated_summary(m, generated, &self.recipe),
                    None => typed_summary(m, &self.new.password),
                };
                Line::new().strong(m.edit_new()).text(DOT).join(summary)
            }
            Field::Password => Line::new().text(MASK),
            Field::Username => plain(&self.new.username),
            Field::Url => plain(&self.new.url),
            Field::Env => plain(&self.new.env),
            Field::Expires => plain(&self.new.expires),
            Field::Otp => match &self.new.otp_uri {
                Some(address) if self.has_changed(field) => {
                    otp_summary(m, address).unwrap_or_else(nothing)
                }
                Some(_) => Line::new().text(m.yes_no(true)),
                None => nothing(),
            },
            Field::Notes if self.new.notes.is_empty() => nothing(),
            Field::Notes => Line::new().text(m.hidden_lines(self.new.notes.lines().count())),
        }
    }

    /// The field being typed: what to show after its label, and where the
    /// text cursor sits after it.
    fn asking(&self, field: Field, typed: &str) -> (Line, usize) {
        let m = self.m;
        if typed.is_empty() {
            let invitation = match field {
                Field::Password => m.add_type_it(),
                Field::Otp => m.edit_paste_otp(),
                Field::Notes => m.edit_add_a_line(),
                Field::Expires => m.completion_message("date").to_string(),
                _ => m.edit_empty_removes(),
            };
            return (Line::new().text(" ").dim(invitation), 0);
        }
        match field {
            // A secret is never echoed: a mask of fixed width instead.
            Field::Password | Field::Otp => (Line::new().text(MASK), MASK.width()),
            _ => {
                let shown = typed.replace('\n', " ⏎ ");
                let width = shown.width();
                (Line::new().text(shown), width)
            }
        }
    }

    fn keys(&self) -> Vec<(&'static str, &'static str)> {
        let m = self.m;
        if self.typing.is_some() {
            return vec![("↵", m.key_keep()), ("esc", m.key_back())];
        }
        let mut keys = vec![("↑↓", m.key_choose()), ("↵", m.key_type())];
        match self.field() {
            Field::Password => keys.push(("g", m.key_generate())),
            _ => keys.push(("⌫", m.key_take_away())),
        }
        keys.push(("ctrl-s", m.key_save()));
        keys.push(("esc", m.key_cancel()));
        keys
    }
}

impl Screen for Card<'_> {
    fn press(&mut self, key: Key) -> Progress {
        self.problem = None;
        match key {
            Key::Interrupt => return Progress::Interrupted,
            // Out of the field first, out of the card then.
            Key::Esc if self.typing.is_some() => self.typing = None,
            Key::Esc => return Progress::Cancelled,
            Key::Save => {
                if self.keep_typed() {
                    return Progress::Done;
                }
            }
            Key::Enter if self.typing.is_some() => {
                self.keep_typed();
            }
            Key::Enter => self.start_typing(),
            Key::Up => {
                if self.keep_typed() {
                    self.row = self.row.saturating_sub(1);
                }
            }
            Key::Down | Key::Tab => {
                if self.keep_typed() {
                    self.row = (self.row + 1).min(FIELDS.len() - 1);
                }
            }
            Key::Backspace => match &mut self.typing {
                Some(typed) => {
                    typed.pop();
                }
                None => self.take_away(),
            },
            Key::Clear => {
                if let Some(typed) = &mut self.typing {
                    typed.clear();
                }
            }
            Key::Text(text) => self.insert(&text),
        }
        Progress::Continue
    }

    fn lines(&mut self, done: bool) -> (Vec<Line>, Option<(usize, usize)>) {
        let m = self.m;
        let mut title = Line::new().strong(self.path);
        if !self.readers.is_empty() {
            title = title.dim(format!("{DOT}{} {}", m.label_readers(), self.readers));
        }
        let mut lines = vec![title, Line::new()];
        let mut cursor = None;

        for (index, field) in FIELDS.into_iter().enumerate() {
            let label = pad_right(m.field_label(field), LABELS);
            let changed = self.has_changed(field);
            if done {
                // What stays on screen is what was changed.
                if changed {
                    lines.push(Line::mark("✓").dim(label).join(self.value(field)));
                }
                continue;
            }
            if index == self.row
                && let Some(typed) = &self.typing
            {
                let (answer, width) = self.asking(field, typed);
                cursor = Some((lines.len(), VALUE_COLUMN + width));
                lines.push(
                    Line::new()
                        .push(Role::Good, " ? ")
                        .text(" ")
                        .dim(label)
                        .join(answer),
                );
                if let Some(problem) = &self.problem {
                    lines.push(
                        Line::more()
                            .text(" ".repeat(LABELS))
                            .strong(problem.as_str()),
                    );
                }
                continue;
            }
            let mut row = Line::more().dim(label).join(self.value(field));
            if changed {
                row = row.dim(format!("{DOT}{}", m.edit_not_saved()));
            }
            lines.push(if index == self.row {
                row.selected()
            } else {
                row
            });
        }
        if !done {
            lines.push(Line::new());
            lines.push(keys_line(&self.keys()));
        }
        (lines, cursor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Lang;

    const OTP: &str = "otpauth://totp/OVH:ops?secret=JBSWY3DPEHPK3PXP&issuer=OVH";

    fn old() -> Secret {
        Secret::parse("hunter2-old\nusername: ops\nurl: ovh.com\nrecovery 1234\n")
    }

    /// Plays keys on a card, and gives what a test looks at.
    fn play(old: &Secret, keys: Vec<Key>) -> (Progress, Secret, Vec<String>) {
        let m = Messages::new(Lang::Fr);
        let readers = ["Ada".to_string(), "Camille".to_string()];
        let mut card = Card::new(&m, "clients/ovh", &readers, old, Recipe::default());
        let mut progress = Progress::Continue;
        for key in keys {
            progress = card.press(key);
        }
        let lines = card.lines(progress == Progress::Done).0;
        (
            progress,
            card.secret(),
            lines.iter().map(Line::plain).collect(),
        )
    }

    fn text(text: &str) -> Vec<Key> {
        text.chars().map(|c| Key::Text(c.to_string())).collect()
    }

    #[test]
    fn shows_every_field_and_no_secret() {
        let (progress, secret, screen) = play(&old(), Vec::new());
        assert_eq!(progress, Progress::Continue);
        assert!(secret == old());
        assert_eq!(
            screen,
            [
                "clients/ovh · lisible par Ada, Camille",
                "",
                "    mot de passe   ••••••••••••••••",
                "    identifiant    ops",
                "    site web       ovh.com",
                "    code 2fa       —",
                "    variable       —",
                "    expire le      —",
                "    notes          1 ligne masquée",
                "",
                "  ↑↓ choisir   ↵ saisir   g générer   ctrl-s enregistrer   esc annuler",
            ]
        );
    }

    #[test]
    fn g_makes_a_password_and_ctrl_s_saves_it() {
        let old = old();
        let (_, _, screen) = play(&old, text("g"));
        assert_eq!(
            screen[2],
            "    mot de passe   nouveau · généré · 20 caractères · 131 bits · pas encore enregistré"
        );
        let mut keys = text("g");
        keys.push(Key::Save);
        let (progress, secret, screen) = play(&old, keys);
        assert_eq!(progress, Progress::Done);
        assert_eq!(secret.changed_fields(&old), ["password"]);
        assert_eq!(
            screen,
            [
                "clients/ovh · lisible par Ada, Camille",
                "",
                " ✓  mot de passe   nouveau · généré · 20 caractères · 131 bits",
            ]
        );
    }

    #[test]
    fn a_typed_password_is_never_on_screen() {
        let mut keys = vec![Key::Enter];
        keys.extend(text("s3cret-typed"));
        let old = old();
        let (_, _, screen) = play(&old, keys.clone());
        assert!(!screen.join("\n").contains("s3cret"), "{screen:?}");
        assert_eq!(screen[2], format!(" ?  mot de passe   {MASK}"));
        keys.push(Key::Enter);
        let (_, secret, screen) = play(&old, keys);
        assert_eq!(secret.password, "s3cret-typed");
        assert!(!screen.join("\n").contains("s3cret"), "{screen:?}");
        // Nothing typed keeps the password that was there.
        let (_, secret, _) = play(&old, vec![Key::Enter, Key::Enter]);
        assert_eq!(secret.password, "hunter2-old");
    }

    #[test]
    fn a_plain_field_starts_from_its_value() {
        let mut keys = vec![Key::Down, Key::Enter];
        keys.extend(text("-admin"));
        keys.push(Key::Save);
        let old = old();
        let (progress, secret, _) = play(&old, keys);
        assert_eq!(progress, Progress::Done);
        assert_eq!(secret.username.as_deref(), Some("ops-admin"));
        assert_eq!(secret.changed_fields(&old), ["username"]);
    }

    #[test]
    fn backspace_takes_a_field_away_but_not_the_password() {
        let old = old();
        let (_, secret, screen) = play(&old, vec![Key::Backspace, Key::Down, Key::Backspace]);
        assert_eq!(secret.password, "hunter2-old");
        assert_eq!(secret.username, None);
        assert_eq!(screen[3], "    identifiant    — · pas encore enregistré");
    }

    #[test]
    fn a_pasted_two_factor_address_is_recognised_and_hidden() {
        let old = old();
        let paste = vec![
            Key::Down,
            Key::Down,
            Key::Down,
            Key::Text(OTP.to_string()),
            Key::Enter,
        ];
        let (_, secret, screen) = play(&old, paste);
        assert_eq!(secret.otp_uri.as_deref(), Some(OTP));
        assert!(screen[5].contains("reconnu · OVH"), "{screen:?}");
        assert!(!screen.join("\n").contains("JBSWY3DP"), "{screen:?}");
    }

    #[test]
    fn a_wrong_value_is_refused_and_says_why() {
        let old = old();
        let mut keys = vec![Key::Down; 4];
        keys.push(Key::Enter);
        keys.extend(text("1 bad"));
        keys.push(Key::Save);
        let (progress, secret, screen) = play(&old, keys);
        assert_eq!(progress, Progress::Continue);
        assert_eq!(secret.env, None);
        assert!(screen[7].contains("nom de variable"), "{screen:?}");
    }

    #[test]
    fn notes_gain_lines_and_keep_theirs() {
        let old = old();
        let mut keys = vec![Key::Down; 6];
        keys.push(Key::Text("support: 09\r\nask for Nour".to_string()));
        keys.push(Key::Enter);
        let (_, secret, screen) = play(&old, keys);
        assert_eq!(secret.notes, "recovery 1234\nsupport: 09\nask for Nour");
        assert!(screen[8].contains("3 lignes masquées"), "{screen:?}");
    }

    #[test]
    fn esc_leaves_the_field_then_the_card() {
        let old = old();
        let mut keys = vec![Key::Down, Key::Enter];
        keys.extend(text("x"));
        keys.push(Key::Esc);
        let (progress, secret, _) = play(&old, keys.clone());
        assert_eq!(progress, Progress::Continue);
        assert!(secret == old);
        keys.push(Key::Esc);
        assert_eq!(play(&old, keys).0, Progress::Cancelled);
    }
}
