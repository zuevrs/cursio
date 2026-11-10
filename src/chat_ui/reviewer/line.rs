//! What starts the reviewer (item 3 of `build235_review_with_another_agent`): an agent that is asked to review a turn is started as a SIDE of the Thread (the Thread's
//! own `side` machinery, `chat_ui::side`) in the way its card says it only reads, never in a way that could edit. A review has no session of the Thread's to fork
//! (the brief carries what the reviewer needs), so its line is the catalogue's own line for the agent, made the way a side's line is made and with no `--fork`.
//!
//! An agent whose card has no such way (`vendors::side::NO_SIDE`) is not offered: the list says so in a tip, and no line is made for it. It is never given a weaker
//! way, because a reviewer that could edit would change the files that the person asked it to read.

use crate::chat_ui::side;
use crate::vendors::VendorSpec;

/// Why an agent whose card has no way that only reads is not offered, for the tip of its row. `who` is the agent's name.
pub(crate) fn no_way_words(who: &str) -> String {
    format!("{who} has no way that only reads, so it is not asked to review")
}

/// Why an agent whose line cannot be held to reading is not offered.
pub(crate) fn no_line_words(who: &str) -> String {
    format!("{who} cannot be started so that it only reads, so it is not asked to review")
}

/// The line that starts the reviewer of the agent called `who`, whose card is `card` and whose line as a Thread is `command` (the catalogue's `start_line`): a SIDE that is
/// held to the way the card names, with no `--fork`. The reason, in a sentence for the tip of the agent's row, where it cannot be made: the card names no way that only
/// reads, or the line cannot be made so that it asks for no more than reading.
pub(crate) fn review_line(command: &str, who: &str, card: &VendorSpec) -> Result<String, String> {
    let way = card.side.ok_or_else(|| no_way_words(who))?;
    side::fresh_line(command, &way, card).ok_or_else(|| no_line_words(who))
}
