//! What the list of `Ask an agent to review…` is made of, and whether a turn has anything to review. Plain data: the window builds the candidates from what it knows (which
//! agents are ready, which one the Thread is with) and this puts them in the order of the menu.

use crate::chat::Item;

/// What the row of the Thread's own agent says at its right, quietly.
pub(crate) const SAME_AGENT: &str = tr_const!("same agent");

/// One agent of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Candidate {
    /// What the catalogue and the config know the agent by (`catalogue::Entry::id`).
    pub id: String,
    /// What a person calls it (`Codex`).
    pub name: String,
    /// It is the agent that this Thread is with: asked, it reviews with fresh eyes, and the row says so.
    pub same: bool,
    /// Why it is not offered, in a sentence for the row's tip, where it is not: its card has no way that only reads, so it would be started with more power than a review
    /// may have. Nothing where it is.
    pub refused: Option<String>,
    /// The line that starts it as a reviewer, held to the way its card says it only reads (`line::review_line`): none where it is refused. A reviewer is never started by
    /// any other line.
    pub line: Option<String>,
}

/// The candidates in the order of the menu: the agents in the order they were given (the first screen's order), and the Thread's own agent last. The order of the
/// others is kept.
pub(crate) fn in_order(mut list: Vec<Candidate>) -> Vec<Candidate> {
    list.sort_by_key(|candidate| candidate.same);
    list
}

/// Whether some words hold code: a line that begins a fenced block.
pub(crate) fn says_code(text: &str) -> bool {
    text.lines().any(|line| {
        let line = line.trim_start();
        line.starts_with("```") || line.starts_with("~~~")
    })
}

/// Whether the turn that ends at `end` (`cards::turn_end`: the place of its footer, or of its last row where it was told again from a session) has anything to
/// review: it changed a file (what the agent's calls say they wrote, as the card at the end of the turn counts them), or it said code. A turn that did neither
/// shows no action. `cwd` is the folder of the Thread, which a relative path is told under.
pub(crate) fn has_something(items: &[Item], end: usize, cwd: &str) -> bool {
    // A turn that a footer ends is read up to its footer and not past it: a turn begins after the footer before it (`cards::turn_start`), so a bound one past its own footer would have it begin
    // after itself and count nothing wherever another turn follows. A turn that was told again has no footer, and its last row is the one that the bound has to take in.
    let to = if matches!(items.get(end), Some(Item::Footer { .. })) { end } else { end.saturating_add(1) }.min(items.len());
    crate::chat_ui::cards::turn_touches_files(items, to, cwd) || crate::chat_ui::rows::turn_answer(items, to).is_some_and(|(_, said)| says_code(&said))
}
