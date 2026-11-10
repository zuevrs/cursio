//! What the rows of Claude Code's and Codex's own screens say that a person chose on them before sending a first message.
//!
//! An agent writes its session file with the first message, so a screen that has sent nothing has no file that says what the person did on it: the mode that Shift+Tab walked to in Claude Code, the
//! level that `/effort` or a menu set in either agent. Both stand on the rows that the screen draws, and the Thread that takes the screen's place would begin at the agent's own defaults, so the
//! rows are read (`read`) and laid UNDER what the files say (`fill`). A word of the screen is only a hint for a pane that has sent nothing: a kind that a file names is the file's, and rows that are
//! not the agent's own (a menu over the box, its words quoted in the text above) say nothing, as they did before.
//!
//! The rows, as the agents draw them (Claude Code 2.1.295 and Codex 0.166.0, read off real screens that nothing was sent to):
//! - Claude Code: the last row, under the box, is the mode (`⏵⏵ auto mode on (shift+tab to cycle) · ← for agents`), which Shift+Tab walks through `auto`, `manual` (`⏸ manual mode on`),
//!   `accept edits` and `plan`. The row above the box, on the right, is the level (`◈ max · /effort`) while nothing has been answered and the box has no second line. The header names the model by its
//!   display name and the billing, which no Thread can be asked for, so no model is read.
//! - Codex: the last two rows are the status (`GPT-6.1-Sol ultra · /path/to/folder`: the model's display name, the level, the folder) and the hint (`← for agents · ? for shortcuts`). The mode is not
//!   on its screen.

use super::session_picks::{Found, Pick};
use crate::sessions::Product;

/// How many of the last rows that have words on them can hold Claude Code's mode row. It is the last one; the rest of the room is for a row or two that the screen keeps under it.
const MODE_ROWS: usize = 6;

/// How many can hold its level row, which stands above the box: the box has a row for each line of what is typed in it, and a box taller than this is far from usual.
const LEVEL_ROWS: usize = 16;

/// What Claude Code's mode row says for each mode it walks through, and the word that its Thread's list and its transcript have for that mode (`manual` is the screen's word for `default`).
/// `bypass permissions` has a row of its own that was not seen on a real screen, so it is not read.
const CLAUDE_MODES: [(&str, &str); 4] = [("auto mode on", "auto"), ("manual mode on", "default"), ("accept edits on", "acceptEdits"), ("plan mode on", "plan")];

/// What the rows of `screen` (the whole screen as text, a row to a line) say that the person chose on the screen of `product`: its mode and its level, in the words that the Thread's list has, and no
/// other kind (no model: both screens name it by a display name). Nothing for an agent whose screen is not read, and nothing for rows that are not the shape described above.
pub fn read(product: Product, screen: &str) -> Found {
    let rows: Vec<&str> = screen.lines().filter(|row| !row.trim().is_empty()).collect();
    let levels: &[&str] = match product.spec().terminal_picks.effort {
        Some(flag) => flag.levels,
        None => &[],
    };
    let (mode, level) = match product {
        Product::Claude => (claude_mode(&rows), claude_level(&rows, levels)),
        Product::Codex => (None, codex_level(&rows, levels)),
        _ => (None, None),
    };
    let is = |word: &str| Pick::Is(word.to_string());
    Found { effort: level.map(is), mode: mode.map(is), ..Found::default() }
}

/// `found` (what the agent's files say that the person did) with what the rows of the screen say laid under it: a kind that a file named stays the file's, and the screen's word fills a kind that no
/// file named. `screen` gives the screen's text, and is asked only where the agent's screen is read and a kind is left to fill; it gives none where the pane does not show the program's own rows
/// (scrolled back, a block folded away).
pub fn fill(mut found: Found, product: Product, screen: impl FnOnce() -> Option<String>) -> Found {
    let room = match product {
        Product::Claude => found.effort.is_none() || found.mode.is_none(),
        Product::Codex => found.effort.is_none(),
        _ => false,
    };
    if !room {
        return found;
    }
    let Some(screen) = screen() else { return found };
    let seen = read(product, &screen);
    found.effort = found.effort.or(seen.effort);
    found.mode = found.mode.or(seen.mode);
    found
}

/// The mode that Claude Code's mode row says, as the id that its Thread has for it: the last of the rows at the bottom that holds the row's glyph (`⏵⏵`, or `⏸` for a mode that asks) and says
/// ` mode on` or `accept edits on`, with the words after the glyph matched whole against the four modes. A row that names another mode, or none that is known, gives nothing.
fn claude_mode(rows: &[&str]) -> Option<&'static str> {
    let row = rows.iter().rev().take(MODE_ROWS).find(|row| (row.contains("⏵⏵") || row.contains('⏸')) && (row.contains(" mode on") || row.contains("accept edits on")))?;
    let after_glyph = row.split_once("⏵⏵").or_else(|| row.split_once('⏸'))?.1;
    let words = after_glyph.trim_start_matches(|ch: char| ch.is_whitespace() || ch == '\u{fe0f}');
    CLAUDE_MODES.iter().find(|(said, _)| begins_with_words(words, said)).map(|(_, id)| *id)
}

/// Whether `text` begins with `said` as whole words: what follows it is no letter or digit.
fn begins_with_words(text: &str, said: &str) -> bool {
    text.strip_prefix(said).is_some_and(|rest| !rest.starts_with(|ch: char| ch.is_alphanumeric()))
}

/// The level that Claude Code's row above the box says, where it is one of the card's `levels` (spelled as the card does): the last row that is shaped as that row is, and no row above it.
fn claude_level(rows: &[&str], levels: &[&'static str]) -> Option<&'static str> {
    let word = rows.iter().rev().take(LEVEL_ROWS).find_map(|row| level_word(row))?;
    levels.iter().find(|level| level.eq_ignore_ascii_case(word)).copied()
}

/// The word of a row shaped `<one symbol> <word> · /effort`, as Claude Code draws its level on the right (spaces stand before it): None for any other row.
fn level_word(row: &str) -> Option<&str> {
    let (symbol, word) = row.trim().strip_suffix(" · /effort")?.split_once(' ')?;
    let mut shown = symbol.chars().filter(|ch| *ch != '\u{fe0f}');
    let one_symbol = shown.next().is_some_and(|ch| !ch.is_alphanumeric()) && shown.next().is_none();
    (one_symbol && !word.is_empty() && !word.contains(char::is_whitespace)).then_some(word)
}

/// The level that Codex's status row says, where it is one of the card's `levels`: the row above the last one, when the last is the hint, and the status ends in `· <a folder>` with the level as
/// the last word before it. The row is read by its end: the first screen of a start says `default` where nothing was chosen, which is no level, and a row that goes on after the folder (a title) is
/// not the shape.
fn codex_level(rows: &[&str], levels: &[&'static str]) -> Option<&'static str> {
    let [.., status, hint] = rows else { return None };
    if !hint.contains("← for agents") {
        return None;
    }
    let (before, folder) = status.trim().rsplit_once(" · ")?;
    if !is_a_path(folder) {
        return None;
    }
    let word = before.split_whitespace().next_back()?;
    levels.iter().find(|level| level.eq_ignore_ascii_case(word)).copied()
}

/// Whether `text` is a path as a screen writes a folder: absolute, under the home folder (`~`), or with a drive letter.
fn is_a_path(text: &str) -> bool {
    let bytes = text.as_bytes();
    text.starts_with(['/', '~']) || (bytes.len() > 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && matches!(bytes[2], b'\\' | b'/'))
}
