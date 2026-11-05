//! What `Server::explain` says of a pane's screen (`screen_prompt_match`, `fix203` t5): a choice that is asked, a spinner that turns, an agent or a shell at its
//! prompt, a turn that was stopped. It is a signal for `cursio wait` and for a person who asks why a pane is where it is, and an agent that says its own state
//! (its hooks) is believed before it (`control::classify_wait_state`). Kept out of `server.rs` so that it is a function of the screen and not of a pane.
//!
//! The last row of what Claude Code 2.1.295 and Codex 0.166.0 really draw is the agent's own foot (Claude Code's `⏵⏵ auto mode on`, Codex's status
//! row), never the row of its box, so a prompt of theirs is found by the cards' frames (`draft_frame::prompt_row`). The old reading of the LAST row stays for
//! a shell and for the older looks, and the marks it knows are the cards' (`draft_frame::marks`), not a list of its own.

use super::stops_on;
use crate::vendors::draft_frame;
use crate::menu;
use std::time::Duration;

/// How long a pane must have printed nothing for its agent's box to count as a prompt. An agent at work redraws its spinner and its clock at least once a
/// second (Codex's `(2s • esc to interrupt)`, Claude Code's spinner row), and Claude Code's own screen at work has no line that says how to stop
/// it (`vendors::readers_tests`), so what keeps a screen at work from being called a prompt is that it still changes.
pub(super) const AT_REST: Duration = Duration::from_secs(2);

/// The glyphs that a spinner of braille turns through.
const SPINNER: &str = "\u{280b}\u{2819}\u{2839}\u{2838}\u{283c}\u{2834}\u{2826}\u{2827}\u{2807}\u{280f}";

/// The one word that says what the screen shows, or nothing. `marked` is the screen with the marks of `menu::PICKED`, `screen` the plain one, `columns` how
/// wide it is and `quiet` how long the pane has printed nothing. In the order of what is surest: a choice, a spinner, a last row that is a prompt (a shell's,
/// or an older agent's box, whose mark row is the last), the box of an agent's own screen when the pane has been quiet, a turn that was stopped.
pub(super) fn screen_prompt_match(marked: &str, screen: &str, columns: usize, quiet: Duration) -> Option<String> {
    if let Some(found) = menu::find(marked) {
        let question = found.question.unwrap_or_else(|| "choice".into());
        return Some(format!("menu: {question}"));
    }
    if spinner_in(screen) {
        return Some("spinner".to_string());
    }
    if let Some(last) = screen.lines().rev().map(str::trim).find(|line| !line.is_empty())
        && ends_at_a_prompt(last)
    {
        return Some(format!("prompt: {last}"));
    }
    // The live box of Claude Code and of Codex is not the last row: the agent's own hint and status rows stand under it. An agent that shows a turn
    // that runs (`agent_sense`) is not at it, and one that shows nothing of the kind is held back by `AT_REST`.
    if quiet >= AT_REST
        && let Some(row) = draft_frame::prompt_row(screen, columns)
    {
        return Some(format!("prompt: {row}"));
    }
    (stops_on(screen) > 0).then(|| "interrupted prompt".to_string())
}

/// Whether the screen shows a spinner that turns: a glyph of `SPINNER` with no braille glyph beside it. A glyph with one beside it is a picture drawn in
/// braille (Codex's start screen has a logo of 17 rows of them, 12 of which have a glyph that a spinner turns through), and a picture does not turn.
fn spinner_in(screen: &str) -> bool {
    let braille = |ch: char| ('\u{2800}'..='\u{28ff}').contains(&ch);
    screen.lines().any(|row| {
        let chars: Vec<char> = row.chars().collect();
        chars.iter().enumerate().any(|(at, &ch)| {
            SPINNER.contains(ch) && !(at > 0 && braille(chars[at - 1])) && !chars.get(at + 1).is_some_and(|&next| braille(next))
        })
    })
}

/// Whether the last row of a screen is a prompt: it begins with the mark of an agent's box (the cards say which, `draft_frame::marks`) or ends as a shell's
/// prompt does.
fn ends_at_a_prompt(last: &str) -> bool {
    last.ends_with('$') || last.ends_with('%') || last.ends_with('>') || draft_frame::marks().iter().any(|mark| last.starts_with(mark))
}
