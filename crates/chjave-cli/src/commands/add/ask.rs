//! The terminal side of the questions of `chjave add`, and of the card of
//! `chjave edit`.
//!
//! The form is drawn in place, in the flow of the shell (not on the
//! alternate screen): when it is over, the answers stay in the history
//! like any other output. At each key the lines are erased and written
//! again; the [`Screen`] decides what they say.
//!
//! Everything is written to the standard error: these are questions, not
//! data.

use std::io::{self, Write};

use crossterm::cursor::{Hide, MoveDown, MoveToColumn, MoveUp, Show};
use crossterm::event::{
    self, DisableBracketedPaste, EnableBracketedPaste, Event, KeyCode, KeyEvent, KeyEventKind,
    KeyModifiers,
};
use crossterm::terminal::{self, Clear, ClearType, disable_raw_mode, enable_raw_mode};
use crossterm::{execute, queue};

use super::form::{Key, Progress};
use crate::style::{Line, Paint};

/// What is drawn and what the keys do, without the terminal.
pub trait Screen {
    /// Applies a key.
    fn press(&mut self, key: Key) -> Progress;
    /// The lines to show, and where the text cursor goes (row, column).
    /// `done` is the last drawing, the one that stays on screen.
    fn lines(&mut self, done: bool) -> (Vec<Line>, Option<(usize, usize)>);
}

/// Shows `screen` until it is done, cancelled or interrupted.
pub fn fill(screen: &mut dyn Screen, paint: Paint) -> io::Result<Progress> {
    let mut area = Area::open()?;
    loop {
        area.draw(screen, paint, false)?;
        let key = match event::read()? {
            Event::Key(key) if key.kind != KeyEventKind::Release => read_key(&key),
            Event::Paste(text) => Some(Key::Text(text)),
            _ => None,
        };
        let Some(key) = key else { continue };
        let progress = screen.press(key);
        if progress != Progress::Continue {
            if progress == Progress::Done {
                // The answers stay on screen, all ticked.
                area.draw(screen, paint, true)?;
                area.close()?;
            } else {
                // Abandoned: nothing was written, nothing stays.
                area.erase()?;
            }
            return Ok(progress);
        }
    }
}

fn read_key(key: &KeyEvent) -> Option<Key> {
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    match key.code {
        KeyCode::Enter => Some(Key::Enter),
        KeyCode::Tab => Some(Key::Tab),
        KeyCode::Up => Some(Key::Up),
        KeyCode::Down => Some(Key::Down),
        KeyCode::Esc => Some(Key::Esc),
        KeyCode::Backspace | KeyCode::Delete => Some(Key::Backspace),
        KeyCode::Char('c') if ctrl => Some(Key::Interrupt),
        KeyCode::Char('u') if ctrl => Some(Key::Clear),
        KeyCode::Char('s') if ctrl => Some(Key::Save),
        KeyCode::Char(_) if ctrl => None,
        KeyCode::Char(c) => Some(Key::Text(c.to_string())),
        _ => None,
    }
}

/// The few lines of the terminal the form is drawn on. Dropping it gives
/// the terminal back, whatever happened.
struct Area {
    err: io::Stderr,
    /// How many rows the cursor sits below the first line of the form.
    cursor_row: u16,
    /// How many rows the last drawing took, minus one.
    last_row: u16,
}

impl Area {
    fn open() -> io::Result<Self> {
        enable_raw_mode()?;
        let mut err = io::stderr();
        execute!(err, EnableBracketedPaste)?;
        Ok(Self {
            err,
            cursor_row: 0,
            last_row: 0,
        })
    }

    fn draw(&mut self, screen: &mut dyn Screen, paint: Paint, done: bool) -> io::Result<()> {
        // One column is kept free: a line that fills the width would wrap
        // on some terminals and the next drawing would start one row off.
        let width = terminal::size().map_or(80, |(columns, _)| usize::from(columns));
        let (lines, cursor) = screen.lines(done);

        // Back to the first line of the form, then erase all of it.
        if self.cursor_row > 0 {
            queue!(self.err, MoveUp(self.cursor_row))?;
        }
        queue!(self.err, MoveToColumn(0), Clear(ClearType::FromCursorDown))?;
        for (row, line) in lines.iter().enumerate() {
            if row > 0 {
                // In raw mode a line break must be spelled out in full.
                write!(self.err, "\r\n")?;
            }
            let mut line = line.clone().fit(width.saturating_sub(1));
            if line.selected {
                // The row under the cursor is coloured from edge to edge.
                line = line.fill(width.saturating_sub(1));
            }
            write!(self.err, "{}", paint.render(&line))?;
        }
        self.last_row = lines.len().saturating_sub(1) as u16;

        match cursor {
            Some((row, column)) => {
                let up = self.last_row.saturating_sub(row as u16);
                if up > 0 {
                    queue!(self.err, MoveUp(up))?;
                }
                queue!(self.err, MoveToColumn(column as u16), Show)?;
                self.cursor_row = row as u16;
            }
            None => {
                queue!(self.err, Hide)?;
                self.cursor_row = self.last_row;
            }
        }
        self.err.flush()
    }

    /// Removes the form from the screen.
    fn erase(&mut self) -> io::Result<()> {
        if self.cursor_row > 0 {
            queue!(self.err, MoveUp(self.cursor_row))?;
        }
        queue!(self.err, MoveToColumn(0), Clear(ClearType::FromCursorDown))?;
        self.cursor_row = 0;
        self.last_row = 0;
        self.err.flush()
    }

    /// Puts the cursor under the form, ready for what comes next.
    fn close(&mut self) -> io::Result<()> {
        let down = self.last_row.saturating_sub(self.cursor_row);
        if down > 0 {
            queue!(self.err, MoveDown(down))?;
        }
        write!(self.err, "\r\n")?;
        self.cursor_row = 0;
        self.last_row = 0;
        self.err.flush()
    }
}

impl Drop for Area {
    fn drop(&mut self) {
        let _ = execute!(self.err, Show, DisableBracketedPaste);
        let _ = disable_raw_mode();
    }
}
