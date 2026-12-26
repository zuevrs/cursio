//! How the last turn of the Thread of a task stands, as the rows of the Thread say it (`Workspace::delegate_look_after`).
//!
//! A Thread that does a task can hold more than one turn: the one that it was given the task in, and those that come after it (a follow-up, a message that a person typed into it, a turn that a restart or the
//! end of the program cut short). A look asks about the LAST of them only: whether a footer of its own ends it, and what it said. The footer of a turn before is no end of a turn that was begun after that footer
//! and has none yet, and the words of a turn before are not the words of one that said nothing. Taken from the whole of the rows they made a turn that was cut look as if it came out well, and gave it the words
//! of the turn before.
//!
//! A message of the person's that the agent has taken (`Item::User` that is not queued) is what begins a turn here, as it does for `chat::run_of`. A message that still waits for its turn begins nothing, so a turn
//! that ended with another waiting behind it is told as it ended. What a replayed session told has no footers (`ChatLog::history`): its last turn is what comes after the last message of the person's in it.

use crate::chat::{self, How, Item};

mod verdict;

/// The last turn of a Thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct LastTurn {
    /// The first row of the turn.
    pub(super) from: usize,
    /// How a footer of its own says that it came out. None for a turn that was begun and has no footer yet (it goes on, it was cut, or the rows were told again after a restart), and in a Thread where no turn
    /// was lived.
    pub(super) how: Option<How>,
}

/// A message that the agent took: the turn that it answers has begun.
fn is_taken(item: &Item) -> bool {
    matches!(item, Item::User { queued: false, .. })
}

fn is_footer(item: &Item) -> bool {
    matches!(item, Item::Footer { .. })
}

/// The last turn of the rows `items`, of which the first `history` were told again from a session (`ChatLog::history`).
pub(super) fn last_turn(items: &[Item], history: usize) -> LastTurn {
    let history = history.min(items.len());
    // A turn that goes on begins after the last footer and after what was told again. A message that the agent took from there on began it, and the footer before it ended the turn before.
    let after = chat::run_start(items, history);
    if let Some(taken) = items[after..].iter().rposition(is_taken) {
        return LastTurn { from: after + taken, how: None };
    }
    match after.checked_sub(1).map(|at| (at, &items[at])) {
        // No message was taken after the last footer: it ends the last turn, which began after the footer before it.
        Some((at, Item::Footer { how, .. })) if at >= history => {
            let from = items[..at].iter().rposition(is_footer).map_or(0, |before| before + 1).max(history);
            // Session replay can omit a footer between two accepted messages.
            let from = items[from..at].iter().rposition(is_taken).map_or(from, |index| from + index);
            LastTurn { from, how: Some(*how) }
        }
        // A restored footer is not a live result. If the Thread closes now,
        // delegate_look_after must not report the words above it as a new failure.
        _ => {
            let from = items[..history].iter().rposition(is_footer).map_or(0, |at| at + 1);
            let from = items[from..history].iter().rposition(is_taken).map_or(from, |index| from + index);
            LastTurn { from, how: None }
        }
    }
}

impl LastTurn {
    /// A clean exit can still be a refusal or a turn without a final answer.
    pub(super) fn outcome(&self, items: &[Item]) -> (Option<How>, Option<String>) {
        if self.how != Some(How::Fine) {
            return (self.how, self.said(items));
        }
        let mut evidence = verdict::Evidence::default();
        for (index, item) in items.iter().enumerate().skip(self.from) {
            match item {
                // Match ChatLog::failed_last even when the provider returned a clean footer.
                Item::Failure(failure) if failure.error => return (Some(How::Failed), None),
                Item::Ask(ask) => evidence.request(ask.answer.as_ref().is_some_and(|answer| answer.ok)),
                Item::Said(text) => evidence.message(index, text),
                _ => {}
            }
        }
        let separate = self.from > 0 && items.get(self.from).is_some_and(is_taken) && is_footer(&items[self.from - 1]);
        match evidence.final_answer() {
            Some(index) => (self.how, self.said(&items[..=index])),
            None if evidence.silent_completion(separate) => (self.how, None),
            None => (Some(How::Stopped), None),
        }
    }

    /// What the turn said last, in words that are not blank: nothing that a turn before it said.
    pub(super) fn said(&self, items: &[Item]) -> Option<String> {
        items.get(self.from..)?.iter().rev().find_map(|item| match item {
            Item::Said(text) if !text.trim().is_empty() => Some(text.clone()),
            _ => None,
        })
    }
}

#[cfg(test)]
mod tests;
