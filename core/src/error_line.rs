//! What an agent says when it fails, as ONE plain line (b781; `fix185` found that the footer of a failed turn kept the agent's line break and a
//! right-to-left mark). An agent's error is its own text: it may break lines and carry tabs, begin with a mark that sets the line to run from the
//! right (U+200F), end with an override (U+202E), hold characters that show nothing (the zero-width ones) and be as long as a log. The footer of the
//! Thread, the line of the terminal's screen, the second line of a failed tab in the rail, the line that says why a pane needs the person and the
//! tooltip of its chip all show it on one line, so it is made once, where the engine takes the failure in (`Engine::turn_ended`, and omp's own
//! mode, `omp_rpc`), and every place that shows it reads the same line. The status that a hook reports of an agent in a terminal is kept the
//! same way (`wire::tidy_said`).
//!
//! The work is `wire::tidy`, which the server keeps every status message by: one line, no control characters, none of the nine marks that turn
//! a line round, and a cut that never tears a letter (`graphemes::head`). What `tidy` leaves in is taken out first (`wire::without_unseen`), and
//! so is each escape sequence, whole (`escapes::without_escapes`): `tidy` makes its control character a space and leaves the letters of the rest
//! of it in the line. An error that has nothing left says what an error that sent no words says.

use crate::escapes::without_escapes;
use crate::wire::{tidy, without_unseen};

/// The most characters of an error that are kept, the ellipsis included. A footer wraps, and a provider's whole sentence is worth having (the
/// request id stands at the end of it); more is a log.
pub const MOST: usize = 2_000;

/// What an error that said nothing is: the words that the engine gives a failure that came with none (`acp::wire::parse`).
pub const SAYS_NOTHING: &str = "it failed";

/// How many pairs of a label and a word, at the end of an error, make a table that was run into its sentence.
const TABLE_PAIRS: usize = 3;

/// What the agent said of its failure as one plain line: its line breaks and tabs are one space, the marks that turn a line round and the ones
/// that show nothing are gone, so are its escape sequences (colours, titles, links), and a text of more than `MOST` characters is cut between whole
/// letters and ends with an ellipsis. An error that is only such marks, or only space, is `SAYS_NOTHING`. A table of facts that the agent ran
/// into the end of its sentence is taken off (`without_table_tail`). Nothing else is changed but the space between words (a run of it is one
/// space), so a text that has none of these is the same text.
pub fn plain(said: &str) -> String {
    tidy(&without_unseen(&without_escapes(said)), MOST).map(|line| without_table_tail(&line)).unwrap_or_else(|| SAYS_NOTHING.to_string())
}

/// `said` without a table of facts that was run into the end of its sentence (`... do not have access to it. Model: x Auth: ApiKey Version: 1.0 Available: x)`):
/// three pairs or more at the end, each a capitalised label, a colon and one word. The sentence stays, and so do the brackets that closed the text. A text with
/// no such end is returned as it is.
pub fn without_table_tail(said: &str) -> String {
    let text = said.trim_end();
    let body = text.trim_end_matches([')', ']']);
    let closing = &text[body.len()..];
    let mut head = body;
    let mut pairs = 0;
    while let Some((before, _value)) = head.trim_end().rsplit_once(' ') {
        let Some(label) = before.trim_end().strip_suffix(':') else { break };
        let (rest, key) = label.rsplit_once(' ').unwrap_or(("", label));
        if !is_label(key) {
            break;
        }
        pairs += 1;
        head = rest;
    }
    if pairs < TABLE_PAIRS || head.trim().is_empty() {
        return said.to_string();
    }
    format!("{}{closing}", head.trim_end())
}

/// Whether `word` can label a fact of a table: a capital and then letters, short (`Model`, `Auth`, `Available`).
fn is_label(word: &str) -> bool {
    let mut letters = word.chars();
    (3..=16).contains(&word.len()) && letters.next().is_some_and(|first| first.is_ascii_uppercase()) && letters.all(|letter| letter.is_ascii_alphabetic())
}
