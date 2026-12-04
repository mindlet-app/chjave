//! What the selector remembers between two keystrokes, and what each key
//! does to it. Nothing here touches the terminal, so all of it is tested.

use chjave_core::search::{self, Hit};
use chjave_core::store::Entry;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// What a key means in the selector.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Up,
    Down,
    PageUp,
    PageDown,
    First,
    Last,
    /// Typed or pasted text, added to the search.
    Insert(String),
    Backspace,
    DeleteWord,
    ClearQuery,
    CopyPassword,
    CopyOtp,
    Quit,
    /// ctrl-c.
    Interrupt,
    Nothing,
}

impl Action {
    pub fn from_key(key: &KeyEvent) -> Self {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Enter => Action::CopyPassword,
            KeyCode::Esc => Action::Quit,
            KeyCode::Up => Action::Up,
            KeyCode::Down => Action::Down,
            KeyCode::PageUp => Action::PageUp,
            KeyCode::PageDown => Action::PageDown,
            KeyCode::Home => Action::First,
            KeyCode::End => Action::Last,
            KeyCode::Backspace => Action::Backspace,
            // A terminal never receives ⌘, so the 2FA code is on ctrl-o
            // ("o" as in OTP).
            KeyCode::Char('o') if ctrl => Action::CopyOtp,
            KeyCode::Char('c') if ctrl => Action::Interrupt,
            // The habits of a shell prompt.
            KeyCode::Char('p' | 'k') if ctrl => Action::Up,
            KeyCode::Char('n' | 'j') if ctrl => Action::Down,
            KeyCode::Char('u') if ctrl => Action::ClearQuery,
            KeyCode::Char('w') if ctrl => Action::DeleteWord,
            KeyCode::Char(_) if ctrl => Action::Nothing,
            KeyCode::Char(c) => Action::Insert(c.to_string()),
            _ => Action::Nothing,
        }
    }
}

/// How the selector ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    Password(Entry),
    Otp(Entry),
    Quit,
    Interrupted,
}

#[derive(Debug, Clone)]
pub struct State {
    /// Every entry, most used first.
    entries: Vec<Entry>,
    pub query: String,
    /// The entries that match the query, best first.
    pub hits: Vec<Hit>,
    /// Which hit is under the cursor.
    pub selected: usize,
    /// The first hit shown, when the list is longer than the screen.
    pub top: usize,
}

impl State {
    /// `entries` must come sorted by use: the first line is selected from
    /// the start, so `chjave` then `↵` is enough for the most used account.
    pub fn new(entries: Vec<Entry>, query: &str) -> Self {
        let mut state = Self {
            entries,
            query: query.to_string(),
            hits: Vec::new(),
            selected: 0,
            top: 0,
        };
        state.search();
        state
    }

    pub fn total(&self) -> usize {
        self.entries.len()
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Applies a key. `page` is how many lines the list shows. Returns the
    /// choice when the key ends the selector.
    pub fn apply(&mut self, action: Action, page: usize) -> Option<Choice> {
        let last = self.hits.len().saturating_sub(1);
        match action {
            Action::Up => self.selected = self.selected.saturating_sub(1),
            Action::Down => self.selected = (self.selected + 1).min(last),
            Action::PageUp => self.selected = self.selected.saturating_sub(page.max(1)),
            Action::PageDown => self.selected = (self.selected + page.max(1)).min(last),
            Action::First => self.selected = 0,
            Action::Last => self.selected = last,
            Action::Insert(text) => {
                // A pasted line break must not end up in the search.
                self.query.extend(text.chars().filter(|c| !c.is_control()));
                self.search();
            }
            Action::Backspace => {
                self.query.pop();
                self.search();
            }
            Action::DeleteWord => {
                let kept = self.query.trim_end();
                let cut = kept.rfind(' ').map_or(0, |space| space + 1);
                self.query.truncate(cut);
                self.search();
            }
            Action::ClearQuery => {
                self.query.clear();
                self.search();
            }
            Action::CopyPassword => return self.current().map(Choice::Password),
            Action::CopyOtp => return self.current().map(Choice::Otp),
            Action::Quit => return Some(Choice::Quit),
            Action::Interrupt => return Some(Choice::Interrupted),
            Action::Nothing => {}
        }
        None
    }

    /// Moves the window so that the selected line is inside it, and
    /// returns the hits to draw. `rows` is how many fit.
    pub fn visible(&mut self, rows: usize) -> &[Hit] {
        let rows = rows.max(1);
        if self.selected < self.top {
            self.top = self.selected;
        } else if self.selected >= self.top + rows {
            self.top = self.selected + 1 - rows;
        }
        let end = (self.top + rows).min(self.hits.len());
        &self.hits[self.top..end]
    }

    fn current(&self) -> Option<Entry> {
        self.hits.get(self.selected).map(|hit| hit.entry.clone())
    }

    /// Runs the search again. The best match becomes the selected line.
    fn search(&mut self) {
        self.hits = search::search(&self.entries, &self.query);
        self.selected = 0;
        self.top = 0;
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn entries(paths: &[&str]) -> Vec<Entry> {
        paths
            .iter()
            .map(|path| {
                let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
                Entry {
                    path: path.to_string(),
                    folder: folder.to_string(),
                    name: name.to_string(),
                }
            })
            .collect()
    }

    pub const STORE: &[&str] = &[
        "mindlet/github",
        "mindlet/ovh",
        "banque/qonto",
        "mindlet/gitlab",
        "perso/github",
        "clients/gitea-atelier",
    ];

    fn typed(text: &str) -> Action {
        Action::Insert(text.to_string())
    }

    #[test]
    fn enter_at_once_takes_the_most_used_entry() {
        let mut state = State::new(entries(STORE), "");
        assert_eq!(state.hits.len(), 6);
        assert_eq!(
            state.apply(Action::CopyPassword, 10),
            Some(Choice::Password(entries(&["mindlet/github"]).remove(0)))
        );
    }

    #[test]
    fn typing_narrows_the_list_and_keeps_the_order_of_use() {
        let mut state = State::new(entries(STORE), "");
        for letter in ["g", "i", "t"] {
            assert_eq!(state.apply(typed(letter), 10), None);
        }
        let paths: Vec<&str> = state
            .hits
            .iter()
            .map(|hit| hit.entry.path.as_str())
            .collect();
        assert_eq!(
            paths,
            [
                "mindlet/github",
                "mindlet/gitlab",
                "perso/github",
                "clients/gitea-atelier"
            ]
        );
        assert_eq!(state.hits[0].positions, [8, 9, 10]);
    }

    #[test]
    fn arrows_move_and_stop_at_the_ends() {
        let mut state = State::new(entries(STORE), "git");
        state.apply(Action::Up, 10);
        assert_eq!(state.selected, 0);
        for _ in 0..10 {
            state.apply(Action::Down, 10);
        }
        assert_eq!(state.selected, 3);
        assert_eq!(
            state.apply(Action::CopyOtp, 10),
            Some(Choice::Otp(entries(&["clients/gitea-atelier"]).remove(0)))
        );
    }

    #[test]
    fn a_new_letter_selects_the_best_match_again() {
        let mut state = State::new(entries(STORE), "");
        state.apply(Action::Down, 10);
        state.apply(Action::Down, 10);
        state.apply(typed("q"), 10);
        assert_eq!(state.selected, 0);
        assert_eq!(state.hits[0].entry.path, "banque/qonto");
    }

    #[test]
    fn enter_on_an_empty_list_does_nothing() {
        let mut state = State::new(entries(STORE), "zzz");
        assert!(state.hits.is_empty());
        assert_eq!(state.apply(Action::CopyPassword, 10), None);
        assert_eq!(state.apply(Action::Quit, 10), Some(Choice::Quit));
    }

    #[test]
    fn edits_the_query() {
        let mut state = State::new(entries(STORE), "min git");
        state.apply(Action::Backspace, 10);
        assert_eq!(state.query, "min gi");
        state.apply(Action::DeleteWord, 10);
        assert_eq!(state.query, "min ");
        state.apply(Action::ClearQuery, 10);
        assert_eq!(state.query, "");
        state.apply(typed("a\nb"), 10);
        assert_eq!(state.query, "ab");
    }

    #[test]
    fn the_window_follows_the_selection() {
        let mut state = State::new(entries(STORE), "");
        assert_eq!(state.visible(3).len(), 3);
        for _ in 0..4 {
            state.apply(Action::Down, 3);
        }
        let shown: Vec<&str> = state
            .visible(3)
            .iter()
            .map(|hit| hit.entry.path.as_str())
            .collect();
        assert_eq!(shown, ["banque/qonto", "mindlet/gitlab", "perso/github"]);
        assert_eq!(state.top, 2);
        state.apply(Action::First, 3);
        assert_eq!(state.visible(3)[0].entry.path, "mindlet/github");
    }

    #[test]
    fn reads_the_keys_of_the_mockup() {
        let key = |code, modifiers| KeyEvent::new(code, modifiers);
        let none = KeyModifiers::NONE;
        assert_eq!(
            Action::from_key(&key(KeyCode::Enter, none)),
            Action::CopyPassword
        );
        assert_eq!(
            Action::from_key(&key(KeyCode::Char('o'), KeyModifiers::CONTROL)),
            Action::CopyOtp
        );
        assert_eq!(Action::from_key(&key(KeyCode::Esc, none)), Action::Quit);
        assert_eq!(
            Action::from_key(&key(KeyCode::Char('c'), KeyModifiers::CONTROL)),
            Action::Interrupt
        );
        assert_eq!(Action::from_key(&key(KeyCode::Char('o'), none)), typed("o"));
        assert_eq!(Action::from_key(&key(KeyCode::Up, none)), Action::Up);
    }
}
