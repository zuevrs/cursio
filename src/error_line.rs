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

/// What the agent said of its failure as one plain line: its line breaks and tabs are one space, the marks that turn a line round and the ones
/// that show nothing are gone, so are its escape sequences (colours, titles, links), and a text of more than `MOST` characters is cut between whole
/// letters and ends with an ellipsis. An error that is only such marks, or only space, is `SAYS_NOTHING`. Nothing else is changed but the space
/// between words (a run of it is one space), so a text that has none of these is the same text.
pub fn plain(said: &str) -> String {
    tidy(&without_unseen(&without_escapes(said)), MOST).unwrap_or_else(|| SAYS_NOTHING.to_string())
}
