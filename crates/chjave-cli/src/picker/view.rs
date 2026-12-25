//! What the selector looks like, as lines. Nothing here touches the
//! terminal: the same function draws the screen and is checked in tests
//! against the mockups.
//!
//! ```text
//! › git                                                     4 / 23
//! ─────────────────────────────────────────────────────────────────
//!   mindlet/github             2fa                    2 min ago
//!   mindlet/gitlab                                       Oct 28
//! ─────────────────────────────────────────────────────────────────
//!   ↵ copy   ctrl-o 2fa code   esc quit                  synced ■
//! ```

use chjave_core::search::Hit;
use chjave_core::usage::Usage;
use unicode_width::UnicodeWidthStr;

use super::state::State;
use crate::dates::Clock;
use crate::messages::Messages;
use crate::style::{Line, Role, pad_left, pad_right, rule};

/// The least room given to the column of paths, as in the mockup.
const PATH_COLUMN: usize = 28;
/// The column that says `2fa`.
const OTP_COLUMN: usize = 6;
/// Room kept at the right for "2 min ago" or "Nov 12, 2025".
const WHEN_COLUMN: usize = 14;

/// What the selector shows besides the entries themselves.
pub struct Details {
    /// Which entries have a code, and when each was last used.
    pub usage: Usage,
    /// The state of the sync, at the right of the footer.
    pub sync: Line,
}

/// One screen, ready to be written.
pub struct Frame {
    pub lines: Vec<Line>,
    /// Where the text cursor goes: column, row.
    pub cursor: (u16, u16),
    /// How many entries the list shows: the size of a page for PgUp/PgDn.
    pub page: usize,
}

pub fn frame(
    state: &mut State,
    details: &Details,
    m: &Messages,
    clock: &Clock,
    width: usize,
    height: usize,
) -> Frame {
    // Four lines are not entries: the search, two rules, the footer.
    let list_rows = height.saturating_sub(4).max(1);
    let found = state.hits.len();
    // When the list does not fit, its last row says how much is hidden.
    let page = if found > list_rows {
        list_rows.saturating_sub(1).max(1)
    } else {
        list_rows
    };

    let mut lines = vec![search_line(state, m, width), rule(width)];

    let path_column = path_column(state, width);
    let selected = state.selected;
    let visible: Vec<Hit> = state.visible(page).to_vec();
    let top_before = state.top;
    for (offset, hit) in visible.iter().enumerate() {
        let is_selected = top_before + offset == selected;
        lines.push(row(hit, details, m, clock, width, path_column, is_selected));
    }
    if found == 0 {
        lines.push(Line::new().text("  ").dim(m.picker_no_match()));
    } else if found > list_rows {
        let above = top_before;
        let below = found - top_before - visible.len();
        lines.push(Line::new().text("  ").dim(m.picker_more(above, below)));
    }
    while lines.len() < 2 + list_rows {
        lines.push(Line::new());
    }

    lines.push(rule(width));
    lines.push(footer(details, m, width));

    let cursor_column = 2 + state.query.width();
    Frame {
        lines: lines.into_iter().map(|line| line.fit(width)).collect(),
        cursor: (cursor_column.min(width.saturating_sub(1)) as u16, 0),
        page,
    }
}

/// `› git                4 / 23`: what is typed, and how much it keeps.
fn search_line(state: &State, m: &Messages, width: usize) -> Line {
    let left = if state.query.is_empty() {
        // One empty cell for the cursor, then the greyed invitation.
        Line::new()
            .strong("› ")
            .text(" ")
            .dim(m.picker_placeholder())
    } else {
        Line::new().strong("› ").text(state.query.as_str())
    };
    let count = if state.query.is_empty() {
        m.entries(state.total())
    } else {
        format!("{} / {}", state.hits.len(), state.total())
    };
    left.with_right(Line::new().dim(count).text("  "), width)
}

/// How wide the column of paths is: wide enough for the longest path,
/// never less than in the mockup, never so wide that the rest falls off.
fn path_column(state: &State, width: usize) -> usize {
    let longest = state
        .entries()
        .iter()
        .map(|entry| entry.path.width())
        .max()
        .unwrap_or(0);
    let room = width.saturating_sub(2 + OTP_COLUMN + WHEN_COLUMN + 2);
    (longest + 2).max(PATH_COLUMN).min(room.max(10))
}

fn row(
    hit: &Hit,
    details: &Details,
    m: &Messages,
    clock: &Clock,
    width: usize,
    path_column: usize,
    selected: bool,
) -> Line {
    let record = details.usage.record(&hit.entry.path);
    let has_otp = record.and_then(|record| record.has_otp).unwrap_or(false);
    let when = record
        .filter(|record| record.last_used > 0)
        .map(|record| clock.ago(m, record.last_used))
        .unwrap_or_default();

    let path = path_with_found_letters(hit, selected)
        .fit(path_column.saturating_sub(2))
        .fill(path_column);
    let room_for_when = width.saturating_sub(2 + path_column + OTP_COLUMN + 2);
    let line = Line::new()
        .text("  ")
        .join(path)
        .dim(pad_right(if has_otp { "2fa" } else { "" }, OTP_COLUMN))
        .dim(pad_left(&when, room_for_when))
        .text("  ");
    if selected {
        line.fill(width).selected()
    } else {
        line
    }
}

/// The path of an entry: the folder greyed, the name in ink, and the
/// letters the search found bold and underlined. Not coloured: the accent is
/// kept for the selection, and one understands why a line is there.
fn path_with_found_letters(hit: &Hit, selected: bool) -> Line {
    let path = &hit.entry.path;
    let name_start = path.chars().count() - hit.entry.name.chars().count();
    let role_at = |index: usize| {
        if hit.positions.contains(&index) {
            Role::Found
        } else if index < name_start {
            Role::Dim
        } else if selected {
            Role::Strong
        } else {
            Role::Text
        }
    };

    // Group neighbours of the same role into one piece.
    let mut line = Line::new();
    let mut piece = String::new();
    let mut piece_role = Role::Text;
    for (index, character) in path.chars().enumerate() {
        let role = role_at(index);
        if role != piece_role && !piece.is_empty() {
            line = line.push(piece_role, std::mem::take(&mut piece));
        }
        piece_role = role;
        piece.push(character);
    }
    line.push(piece_role, piece)
}

/// The keys, each with what it does, and the state of the sync.
fn footer(details: &Details, m: &Messages, width: usize) -> Line {
    let keys = [
        ("↵", m.key_copy()),
        ("ctrl-o", m.key_otp()),
        ("esc", m.key_quit()),
    ];
    keys_line(&keys).with_right(details.sync.clone().text("  "), width)
}

/// `  ↵ copy   ctrl-o 2fa code   esc quit`: every visible action carries
/// its key.
pub fn keys_line(keys: &[(&str, &str)]) -> Line {
    let mut line = Line::new().text("  ");
    for (index, (key, action)) in keys.iter().enumerate() {
        let gap = if index + 1 < keys.len() { "   " } else { "" };
        line = line.strong(*key).dim(format!(" {action}{gap}"));
    }
    line
}

#[cfg(test)]
mod tests {
    use super::super::state::tests::{STORE, entries};
    use super::super::state::{Action, State};
    use super::*;
    use crate::lang::Lang;
    use crate::style::Paint;
    use chjave_core::secret::Secret;
    use jiff::tz::TimeZone;

    const NOW: u64 = 1_794_488_400;

    fn details() -> Details {
        let mut usage = Usage::default();
        usage.mark_used("mindlet/github", NOW - 120);
        let with_code = Secret::parse("x\notpauth://totp/x?secret=GEZDGNBV");
        usage.learn("mindlet/github", &with_code);
        usage.mark_used("perso/github", NOW - 23 * 86_400);
        usage.learn("perso/github", &with_code);
        Details {
            usage,
            sync: Line::new().dim("synchronisé ").text("■"),
        }
    }

    fn draw(state: &mut State, width: usize, height: usize) -> Vec<String> {
        let m = Messages::new(Lang::Fr);
        let clock = Clock::stopped(NOW, TimeZone::get("Europe/Paris").unwrap());
        frame(state, &details(), &m, &clock, width, height)
            .lines
            .iter()
            .map(Line::plain)
            .collect()
    }

    #[test]
    fn draws_the_selector_of_the_mockup() {
        let mut state = State::new(entries(STORE), "");
        let lines = draw(&mut state, 70, 12);
        assert_eq!(lines.len(), 12);
        assert_eq!(
            lines[0],
            "›  Chercher une entrée                                     6 entrées  "
        );
        assert_eq!(lines[1], "─".repeat(70));
        assert_eq!(
            lines[2],
            "  mindlet/github              2fa                       il y a 2 min  "
        );
        assert_eq!(lines[3].trim_end(), "  mindlet/ovh");
        assert_eq!(lines[10], "─".repeat(70));
        assert_eq!(
            lines[11],
            "  ↵ copier   ctrl-o code 2fa   esc quitter             synchronisé ■  "
        );
        assert!(lines.iter().all(|line| line.width() <= 70));
    }

    #[test]
    fn the_filter_shows_a_counter_and_the_found_letters() {
        let mut state = State::new(entries(STORE), "git");
        let m = Messages::new(Lang::Fr);
        let clock = Clock::stopped(NOW, TimeZone::get("Europe/Paris").unwrap());
        let frame = frame(&mut state, &details(), &m, &clock, 70, 12);
        assert!(frame.lines[0].plain().starts_with("› git"));
        assert!(frame.lines[0].plain().ends_with("4 / 6  "));
        assert_eq!(frame.cursor, (5, 0));

        // The selected row: coloured from edge to edge, "git" underlined.
        let first = &frame.lines[2];
        assert!(first.selected);
        assert_eq!(first.width(), 70);
        let found: Vec<&str> = first
            .spans
            .iter()
            .filter(|span| span.role == Role::Found)
            .map(|span| span.text.as_str())
            .collect();
        assert_eq!(found, ["git"]);
        let painted = Paint::Full.render(first);
        assert!(painted.contains("1;4;38;2;11;12;15;48;2;182;174;238mgit"));

        // The other rows are not selected.
        assert!(!frame.lines[3].selected);
        assert!(frame.lines[5].plain().contains("clients/gitea-atelier"));
    }

    #[test]
    fn says_how_much_is_hidden_when_the_list_is_long() {
        let mut state = State::new(entries(STORE), "");
        // 8 rows: 4 for the list, the last of which is the indicator.
        let lines = draw(&mut state, 70, 8);
        assert_eq!(lines[5], "  ↓ 3 de plus");
        for _ in 0..4 {
            state.apply(Action::Down, 3);
        }
        let lines = draw(&mut state, 70, 8);
        assert!(lines[4].contains("perso/github"));
        assert_eq!(lines[5], "  ↑ 2 au-dessus · ↓ 1 de plus");
    }

    #[test]
    fn says_when_nothing_matches() {
        let mut state = State::new(entries(STORE), "zzz");
        let lines = draw(&mut state, 70, 12);
        assert!(lines[0].ends_with("0 / 6  "));
        assert_eq!(lines[2], "  Aucune entrée ne correspond.");
    }

    #[test]
    fn a_narrow_terminal_cuts_instead_of_wrapping() {
        let mut state = State::new(entries(STORE), "");
        let lines = draw(&mut state, 30, 8);
        assert!(lines.iter().all(|line| line.width() <= 30), "{lines:#?}");
    }
}
