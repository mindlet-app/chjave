//! Picking a version in the list `chjave log` shows, without the terminal.

use crate::commands::DOT;
use crate::commands::add::ask::Screen;
use crate::commands::add::form::{Key, Progress};
use crate::messages::Messages;
use crate::picker::view::keys_line;
use crate::style::Line;

/// How many versions are on screen at once.
const SHOWN: usize = 12;

pub struct Choice<'a> {
    m: &'a Messages,
    path: &'a str,
    rows: Vec<Line>,
    row: usize,
    /// The first row on screen.
    top: usize,
}

impl<'a> Choice<'a> {
    /// `rows` holds the versions, newest first: the one before the current
    /// one is the likely choice, and starts selected.
    pub fn new(m: &'a Messages, path: &'a str, rows: Vec<Line>) -> Self {
        Self {
            m,
            path,
            row: 1.min(rows.len().saturating_sub(1)),
            rows,
            top: 0,
        }
    }

    pub fn chosen(&self) -> usize {
        self.row
    }
}

impl Screen for Choice<'_> {
    fn press(&mut self, key: Key) -> Progress {
        match key {
            Key::Interrupt => return Progress::Interrupted,
            Key::Esc => return Progress::Cancelled,
            Key::Enter => return Progress::Done,
            Key::Up => self.row = self.row.saturating_sub(1),
            Key::Down | Key::Tab => self.row = (self.row + 1).min(self.rows.len() - 1),
            _ => {}
        }
        if self.row < self.top {
            self.top = self.row;
        } else if self.row >= self.top + SHOWN {
            self.top = self.row + 1 - SHOWN;
        }
        Progress::Continue
    }

    fn lines(&mut self, done: bool) -> (Vec<Line>, Option<(usize, usize)>) {
        let m = self.m;
        if done {
            // The preview that follows says which one was chosen.
            return (Vec::new(), None);
        }
        let mut lines = vec![
            Line::new()
                .strong(self.path)
                .dim(format!("{DOT}{}", m.log_versions(self.rows.len()))),
            Line::new(),
        ];
        for (index, row) in self.rows.iter().enumerate().skip(self.top).take(SHOWN) {
            lines.push(if index == self.row {
                row.clone().selected()
            } else {
                row.clone()
            });
        }
        let below = self.rows.len().saturating_sub(self.top + SHOWN);
        if self.top > 0 || below > 0 {
            lines.push(Line::new().text("  ").dim(m.picker_more(self.top, below)));
        }
        lines.push(Line::new());
        lines.push(keys_line(&[
            ("↑↓", m.key_choose()),
            ("↵", m.key_see_changes()),
            ("esc", m.key_cancel()),
        ]));
        (lines, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Lang;

    fn play(count: usize, keys: Vec<Key>) -> (Progress, usize, Vec<String>) {
        let m = Messages::new(Lang::Fr);
        let rows = (0..count)
            .map(|index| Line::new().text(format!("  v{}", count - index)))
            .collect();
        let mut choice = Choice::new(&m, "mindlet/github", rows);
        let mut progress = Progress::Continue;
        for key in keys {
            progress = choice.press(key);
        }
        let lines = choice.lines(false).0;
        let selected = lines.iter().filter(|line| line.selected).map(Line::plain);
        (progress, choice.chosen(), selected.collect())
    }

    #[test]
    fn the_version_before_starts_selected() {
        let (_, chosen, selected) = play(4, Vec::new());
        assert_eq!(chosen, 1);
        assert_eq!(selected, ["  v3"]);
        let (progress, chosen, _) = play(4, vec![Key::Down, Key::Enter]);
        assert_eq!(progress, Progress::Done);
        assert_eq!(chosen, 2);
        assert_eq!(play(4, vec![Key::Esc]).0, Progress::Cancelled);
    }

    #[test]
    fn a_long_past_scrolls() {
        let (_, chosen, selected) = play(30, vec![Key::Down; 40]);
        assert_eq!(chosen, 29);
        assert_eq!(selected, ["  v1"]);
        let mut keys = vec![Key::Down; 40];
        keys.extend(vec![Key::Up; 40]);
        assert_eq!(play(30, keys).2, ["  v30"]);
    }
}
