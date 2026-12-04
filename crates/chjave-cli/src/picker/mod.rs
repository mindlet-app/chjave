//! The selector: bare `chjave` on a terminal.
//!
//! It takes the whole terminal, on the "alternate screen": the shell
//! history comes back untouched when it closes. Type a few letters, the
//! list narrows; `↵` copies the password, `ctrl-o` the 2FA code.
//!
//! Three small parts:
//! - `state`: what is typed and selected, and what each key does;
//! - `view`: the lines to show for a state;
//! - this file: the terminal itself, with the `crossterm` crate.
//!
//! `ratatui` is not used: the screen is a list of lines redrawn whole at
//! each key, which `crossterm` alone does in a few calls.

pub mod state;
pub mod view;

use std::io::{self, Write};

use crossterm::cursor::{Hide, MoveTo, Show};
use crossterm::event::{self, DisableBracketedPaste, EnableBracketedPaste, Event, KeyEventKind};
use crossterm::terminal::{
    self, Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode,
    enable_raw_mode,
};
use crossterm::{execute, queue};

use self::state::{Action, Choice, State};
use self::view::{Details, Frame};
use crate::dates::Clock;
use crate::messages::Messages;
use crate::style::Paint;

/// Shows the selector until the person chooses or leaves.
pub fn choose(
    mut state: State,
    details: &Details,
    m: &Messages,
    clock: &Clock,
    paint: Paint,
) -> io::Result<Choice> {
    let mut screen = Screen::enter()?;
    loop {
        let (width, height) = terminal::size()?;
        let frame = view::frame(
            &mut state,
            details,
            m,
            clock,
            usize::from(width),
            usize::from(height),
        );
        screen.draw(&frame, paint)?;

        let action = match event::read()? {
            Event::Key(key) if key.kind != KeyEventKind::Release => Action::from_key(&key),
            Event::Paste(text) => Action::Insert(text),
            // A resize, or anything else: just draw again.
            _ => Action::Nothing,
        };
        if let Some(choice) = state.apply(action, frame.page) {
            return Ok(choice);
        }
    }
}

/// The terminal while the selector owns it. Dropping it gives the
/// terminal back as it was, whatever happened, even a panic.
struct Screen {
    out: io::Stdout,
}

impl Screen {
    fn enter() -> io::Result<Self> {
        // "Raw mode": keys arrive one by one, unechoed, ctrl-c included.
        enable_raw_mode()?;
        let mut out = io::stdout();
        execute!(out, EnterAlternateScreen, EnableBracketedPaste)?;
        Ok(Self { out })
    }

    fn draw(&mut self, frame: &Frame, paint: Paint) -> io::Result<()> {
        queue!(self.out, Hide)?;
        for (row, line) in frame.lines.iter().enumerate() {
            // Erase before writing: a row that fills the whole width
            // leaves the cursor on its last cell, and erasing after would
            // eat that cell.
            queue!(
                self.out,
                MoveTo(0, row as u16),
                Clear(ClearType::CurrentLine)
            )?;
            write!(self.out, "{}", paint.render(line))?;
        }
        queue!(self.out, MoveTo(frame.cursor.0, frame.cursor.1), Show)?;
        self.out.flush()
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        let _ = execute!(self.out, Show, DisableBracketedPaste, LeaveAlternateScreen);
        let _ = disable_raw_mode();
    }
}
