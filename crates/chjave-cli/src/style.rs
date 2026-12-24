//! How a line of text looks: bold, greyed, or sitting on a coloured badge.
//!
//! A command never writes a colour. It builds a [`Line`] out of pieces that
//! each have a [`Role`] ("strong", "dim", "the accent badge"…), exactly like
//! the mockups do. [`Paint`] then turns the roles into what the terminal in
//! front of us can show: full colour, the 16 basic colours, bold only, or
//! nothing at all when the output goes to a file or a pipe.
//!
//! Two rules from the art direction live here:
//! - a colour is always a background with a dark text chosen by us, so it
//!   reads the same on a dark and on a light terminal;
//! - the symbols `✓ ! ✗` carry the meaning. Without colour the line still
//!   says everything.

use std::env;

use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// What a piece of text is, not what it looks like.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// Normal text.
    Text,
    /// What the eye should read first.
    Strong,
    /// Secondary: a label, a detail.
    Dim,
    /// The letters a search found: bold and underlined, never coloured.
    Found,
    /// The accent badge: "this just happened", "you are here".
    Good,
    /// The orange badge: "look at this".
    Warn,
    /// The red badge: "this failed".
    Bad,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub role: Role,
    pub text: String,
}

/// One line of the terminal, as pieces.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Line {
    pub spans: Vec<Span>,
    /// The line under the cursor in a list: the whole row takes the accent.
    pub selected: bool,
}

impl Line {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(mut self, role: Role, text: impl Into<String>) -> Self {
        let text = text.into();
        if !text.is_empty() {
            self.spans.push(Span { role, text });
        }
        self
    }

    pub fn text(self, text: impl Into<String>) -> Self {
        self.push(Role::Text, text)
    }

    pub fn strong(self, text: impl Into<String>) -> Self {
        self.push(Role::Strong, text)
    }

    pub fn dim(self, text: impl Into<String>) -> Self {
        self.push(Role::Dim, text)
    }

    /// Adds every piece of `other` after the pieces of this line.
    pub fn join(mut self, other: Line) -> Self {
        self.spans.extend(other.spans);
        self
    }

    /// `✓` on its accent badge, then a space. Starts a line that says what
    /// just happened.
    pub fn ok() -> Self {
        Self::new().push(Role::Good, " ✓ ").text(" ")
    }

    /// `!` on its orange badge.
    pub fn warn() -> Self {
        Self::new().push(Role::Warn, " ! ").text(" ")
    }

    /// `✗` on its red badge.
    pub fn fail() -> Self {
        Self::new().push(Role::Bad, " ✗ ").text(" ")
    }

    /// A line that continues the one above: it starts under the text that
    /// follows a badge.
    pub fn more() -> Self {
        Self::new().text("    ")
    }

    /// A greyed mark where a badge would be, for what needs no attention.
    pub fn mark(symbol: &str) -> Self {
        Self::new().dim(format!(" {symbol} ")).text(" ")
    }

    /// A label in a column, then room for its value.
    pub fn field(indent: usize, label: &str, width: usize) -> Self {
        Self::new()
            .text(" ".repeat(indent))
            .dim(pad_right(label, width))
    }

    pub fn selected(mut self) -> Self {
        self.selected = true;
        self
    }

    /// How many columns the line takes on screen.
    pub fn width(&self) -> usize {
        self.spans.iter().map(|span| span.text.width()).sum()
    }

    /// Cuts the line so that it fits in `width` columns. A line that wraps
    /// would break a screen that is redrawn in place.
    pub fn fit(mut self, width: usize) -> Self {
        let mut room = width;
        let mut kept = Vec::new();
        for mut span in self.spans {
            if room == 0 {
                break;
            }
            if span.text.width() > room {
                span.text = cut(&span.text, room);
            }
            room -= span.text.width();
            kept.push(span);
        }
        self.spans = kept;
        self
    }

    /// Adds spaces until the line is `width` columns wide.
    pub fn fill(self, width: usize) -> Self {
        let missing = width.saturating_sub(self.width());
        self.text(" ".repeat(missing))
    }

    /// Puts `right` against the right edge of a line `width` columns wide.
    pub fn with_right(self, right: Line, width: usize) -> Self {
        let gap = width.saturating_sub(self.width() + right.width()).max(1);
        self.text(" ".repeat(gap)).join(right)
    }

    /// The text alone, without any style: what the tests compare, and
    /// what `chjave mcp` sends.
    pub fn plain(&self) -> String {
        self.spans.iter().map(|span| span.text.as_str()).collect()
    }
}

/// `text`, then spaces up to `width` columns.
pub fn pad_right(text: &str, width: usize) -> String {
    let missing = width.saturating_sub(text.width());
    format!("{text}{}", " ".repeat(missing))
}

/// Spaces, then `text`, ending at column `width`.
pub fn pad_left(text: &str, width: usize) -> String {
    let missing = width.saturating_sub(text.width());
    format!("{}{text}", " ".repeat(missing))
}

/// `text` without what acts on a terminal instead of being read: escape
/// sequences, line breaks, marks that reverse the order of the letters. For
/// what somebody else wrote: the name in a key, the message of a commit.
pub fn clean(text: &str) -> String {
    text.chars().filter(|c| !is_hidden(*c)).collect()
}

/// True for a character that is not seen, but acts on what is.
pub fn is_hidden(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
}

/// The start of `text` that fits in `width` columns, ending with `…` when
/// something was left out.
pub fn cut(text: &str, width: usize) -> String {
    if text.width() <= width {
        return text.to_string();
    }
    let mut kept = String::new();
    let mut used = 0;
    for c in text.chars() {
        let w = c.width().unwrap_or(0);
        // Keep one column for the "…".
        if used + w + 1 > width {
            break;
        }
        kept.push(c);
        used += w;
    }
    if width > 0 {
        kept.push('…');
    }
    kept
}

/// A progress or countdown bar: a thick stroke, then a thin one.
pub fn gauge(fraction: f64, columns: usize) -> Line {
    let full = (columns as f64 * fraction.clamp(0.0, 1.0)).round() as usize;
    Line::new()
        .text("━".repeat(full))
        .dim("─".repeat(columns - full))
}

/// A rule across the screen.
pub fn rule(width: usize) -> Line {
    Line::new().dim("─".repeat(width))
}

/// What the terminal in front of us can show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paint {
    /// A file, a pipe, or a terminal that understands nothing: text only.
    Nothing,
    /// Bold, underline, grey, but no colour: what `NO_COLOR` asks for.
    StylesOnly,
    /// The 16 colours every terminal has.
    Basic,
    /// The 256-colour palette.
    Palette,
    /// Any colour: the exact ones of the mockups.
    Full,
}

impl Paint {
    /// Chooses for one output stream. `is_terminal` says whether a person
    /// is looking at it; `no_color` is the `--no-color` option.
    ///
    /// The rules are those of clig.dev and no-color.org.
    pub fn detect(is_terminal: bool, no_color: bool) -> Self {
        let var = |name: &str| env::var(name).unwrap_or_default();
        Self::choose(
            is_terminal,
            no_color || !var("NO_COLOR").is_empty(),
            &var("TERM"),
            &var("COLORTERM"),
        )
    }

    fn choose(is_terminal: bool, no_color: bool, term: &str, colorterm: &str) -> Self {
        if !is_terminal || term == "dumb" {
            Paint::Nothing
        } else if no_color {
            Paint::StylesOnly
        } else if colorterm == "truecolor" || colorterm == "24bit" {
            Paint::Full
        } else if term.contains("256color") {
            Paint::Palette
        } else {
            Paint::Basic
        }
    }

    /// The line as the terminal must receive it, escape codes included.
    pub fn render(self, line: &Line) -> String {
        let mut text = String::new();
        for span in &line.spans {
            let codes = self.codes(span.role, line.selected);
            if codes.is_empty() {
                text.push_str(&span.text);
            } else {
                text.push_str(&format!("\x1b[{codes}m{}\x1b[0m", span.text));
            }
        }
        text
    }

    /// The "SGR" codes of a role: the numbers between `ESC[` and `m`.
    /// 1 is bold, 2 is faint, 4 is underlined, 7 swaps text and background.
    fn codes(self, role: Role, selected: bool) -> String {
        if self == Paint::Nothing {
            return String::new();
        }
        if selected {
            // The whole row sits on Lavande, in dark text. Grey would not
            // be readable on it, so "dim" becomes normal there.
            let weight = match role {
                Role::Strong => "1;",
                Role::Found => "1;4;",
                _ => "",
            };
            return format!("{weight}{}", self.badge(LAVANDE, 105, 147));
        }
        match role {
            // Without colour a mark loses its badge, not its meaning
            // (mockup 28): ✓ ! ✗ say it all.
            Role::Good | Role::Warn | Role::Bad if self == Paint::StylesOnly => String::new(),
            Role::Text => String::new(),
            Role::Strong => "1".to_string(),
            Role::Dim => "2".to_string(),
            Role::Found => "1;4".to_string(),
            Role::Good => format!("1;{}", self.badge(LAVANDE, 105, 147)),
            Role::Warn => format!("1;{}", self.badge(SIGNAL, 103, 203)),
            Role::Bad => format!("1;{}", self.badge(BRIQUE, 101, 209)),
        }
    }

    /// A coloured background with the dark text that goes on it, in the
    /// best form this terminal knows.
    fn badge(self, (r, g, b): (u8, u8, u8), basic: u8, palette: u8) -> String {
        let (nr, ng, nb) = NUIT;
        match self {
            Paint::Full => format!("38;2;{nr};{ng};{nb};48;2;{r};{g};{b}"),
            Paint::Palette => format!("38;5;16;48;5;{palette}"),
            Paint::Basic => format!("30;{basic}"),
            // No colour allowed: the selected row swaps text and
            // background instead.
            Paint::StylesOnly => "7".to_string(),
            Paint::Nothing => String::new(),
        }
    }
}

// The palette, as in `design/kit.py`. A terminal does not say whether it is
// light or dark, so every badge sets its text and its background: Lavande,
// the accent of the dark theme, reads the same on both.
/// Lavande `#B6AEEE`: the selection, what just happened.
const LAVANDE: (u8, u8, u8) = (0xB6, 0xAE, 0xEE);
/// Signal `#FF6A3D`: a warning.
const SIGNAL: (u8, u8, u8) = (0xFF, 0x6A, 0x3D);
/// Brique `#FF8A6B`: an error, in its dark-theme shade.
const BRIQUE: (u8, u8, u8) = (0xFF, 0x8A, 0x6B);
/// Nuit `#0B0C0F`: the text on a badge.
const NUIT: (u8, u8, u8) = (0x0B, 0x0C, 0x0F);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_acts_on_the_terminal_is_taken_out() {
        assert_eq!(clean("Ada\u{1b}[2J\nExample"), "Ada[2JExample");
        assert_eq!(clean("a\u{202e}b"), "ab");
        assert_eq!(clean("Édith 🔑"), "Édith 🔑");
    }

    #[test]
    fn a_pipe_gets_text_only() {
        let line = Line::ok().strong("copied").dim(" · 45 s");
        assert_eq!(Paint::Nothing.render(&line), " ✓  copied · 45 s");
        assert_eq!(line.plain(), " ✓  copied · 45 s");
    }

    #[test]
    fn no_color_keeps_bold_and_drops_colour() {
        let line = Line::new().strong("a").dim("b");
        let text = Paint::StylesOnly.render(&line);
        assert_eq!(text, "\x1b[1ma\x1b[0m\x1b[2mb\x1b[0m");
        let badge = Paint::StylesOnly.render(&Line::ok());
        assert!(!badge.contains("38;") && !badge.contains("48;"));
        assert_eq!(badge, " ✓  ");
    }

    #[test]
    fn full_colour_uses_the_exact_palette() {
        let text = Paint::Full.render(&Line::ok());
        assert!(text.contains("48;2;182;174;238"), "{text:?}");
        let text = Paint::Full.render(&Line::fail());
        assert!(text.contains("48;2;255;138;107"), "{text:?}");
    }

    #[test]
    fn chooses_from_the_environment() {
        assert_eq!(
            Paint::choose(false, false, "xterm", "truecolor"),
            Paint::Nothing
        );
        assert_eq!(Paint::choose(true, false, "dumb", ""), Paint::Nothing);
        assert_eq!(
            Paint::choose(true, true, "xterm", "truecolor"),
            Paint::StylesOnly
        );
        assert_eq!(
            Paint::choose(true, false, "xterm", "truecolor"),
            Paint::Full
        );
        assert_eq!(
            Paint::choose(true, false, "xterm-256color", ""),
            Paint::Palette
        );
        assert_eq!(Paint::choose(true, false, "xterm", ""), Paint::Basic);
    }

    #[test]
    fn a_selected_row_is_coloured_from_edge_to_edge() {
        let line = Line::new().dim("a/").strong("b").fill(6).selected();
        let text = Paint::Full.render(&line);
        assert_eq!(text.matches("48;2;182;174;238").count(), 3);
        // Grey on the accent would be unreadable: no "faint" code on that row.
        assert!(!text.contains("[2m") && !text.contains("[2;"));
    }

    #[test]
    fn fits_a_line_in_the_width() {
        let line = Line::new().text("abc").strong("défghij").fit(6);
        assert_eq!(line.plain(), "abcdé…");
        assert_eq!(line.width(), 6);
        assert_eq!(cut("abc", 3), "abc");
    }

    #[test]
    fn pushes_the_right_part_to_the_edge() {
        let line = Line::new().text("ab").with_right(Line::new().dim("yz"), 8);
        assert_eq!(line.plain(), "ab    yz");
    }

    #[test]
    fn draws_a_gauge() {
        assert_eq!(gauge(0.6, 20).plain(), "━".repeat(12) + &"─".repeat(8));
    }
}
