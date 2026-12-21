//! Stepping through the questions of the Board with the keyboard: `N` takes the keys to the next card that asks, `P` to the one before it, in the cards that the Board shows (a view that took cards
//! off leaves their questions out, and says how many are hidden when nothing is left to step to). The card the keys come to is the one that is open on the Board, with its project, what it asks and
//! its own buttons, so a step is a look at one question at a time with the replies where they always are; what a step does not do is answer, so nothing is sent by it.
//!
//! The order is the one the keys walk, lane by lane, a family down from its head. A step is asked of the Board as it lies now, each time, so a question that was answered in the Thread, or by a
//! button, is not a stop any more, and the keys that were on a card that is not asking now start from the first question: the card of an answer moves to another lane and the next question is
//! the first one left. A step does not go round: at the end it says so, and the person who has been through every question is not taken round them again.

use super::*;

/// What a step finds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Step {
    /// The card that asks next.
    To(usize),
    /// The keys are on the last card that asks, in the way the step goes: there is no other to go to.
    End,
    /// No card that the Board shows asks.
    Nothing,
}

/// Where a step from the card `from` goes: `order` is the cards that the Board shows, in the way the keys walk them, and `asking` says which of them ask. After the card that the keys are on, or
/// before it with `back`; the keys that are on no card that asks start from the first question (the last, with `back`).
pub(super) fn step(order: &[usize], asking: impl Fn(usize) -> bool, from: usize, back: bool) -> Step {
    if !order.iter().any(|&ix| asking(ix)) {
        return Step::Nothing;
    }
    let at = order.iter().position(|&ix| ix == from).filter(|_| asking(from));
    let found = match (at, back) {
        (Some(at), false) => order[at + 1..].iter().copied().find(|&ix| asking(ix)),
        (Some(at), true) => order[..at].iter().rev().copied().find(|&ix| asking(ix)),
        (None, false) => order.iter().copied().find(|&ix| asking(ix)),
        (None, true) => order.iter().rev().copied().find(|&ix| asking(ix)),
    };
    found.map_or(Step::End, Step::To)
}

impl Workspace {
    /// A press of `N` (the next question) or of `P` (the one before): the keys go to the card, which is brought into sight. Where there is none to go to, the card that the keys are on says so, and
    /// says how many questions the view hides when it hides some.
    pub(super) fn question_step(&mut self, back: bool, cx: &mut Context<Self>) {
        let Some(cursor) = self.overview.as_ref().map(|overview| overview.cursor) else { return };
        let agents = self.agents(cx);
        let laid = self.board_layout(&agents, cx);
        let lanes = trays::lanes_of(&laid.by_col);
        let order: Vec<usize> = lanes.concat();
        let asking: Vec<bool> = (0..self.tabs.len()).map(|ix| laid.shows(ix) && self.card_stand(ix, &agents).asks).collect();
        let found = step(&order, |ix| asking.get(ix).copied().unwrap_or(false), cursor, back);
        let words = match found {
            Step::To(next) => {
                let place = self.overview.as_ref().and_then(|overview| self.lane_place(next, &lanes, &laid, &agents, overview.width, cx));
                if let Some(overview) = self.overview.as_mut() {
                    overview.cursor = next;
                    // The keys have moved it: that card is the one that is open, where the pointer is on none.
                    overview.inbox.keyed.set(true);
                    if let Some((slot, top, bottom, content_h)) = place {
                        overview.reveal_tray(slot);
                        overview.reveal_in_lane(slot, top, bottom, content_h);
                    }
                }
                cx.notify();
                return;
            }
            Step::End => tr!("No more questions in this view"),
            Step::Nothing => tr!("No question in this view"),
        };
        // The questions that the view hides, which a step would have gone to: not the cards that only failed or ended unseen, which call for the person but ask nothing.
        let hidden = self.overview.as_ref().map_or(0, |overview| overview.seen.borrow().hidden.questions);
        let said = if hidden > 0 {
            format!("{words} \u{b7} {}", tr_n!(hidden, "{n} more is hidden by the view", "{n} more are hidden by the view"))
        } else {
            words.to_string()
        };
        // The card to say it on: the one the keys are on, or the first the Board shows.
        let on = if laid.shows(cursor) { Some(cursor) } else { order.first().copied() };
        if let Some(tab) = on.and_then(|ix| self.tabs.get(ix)).map(|tab| tab.id) {
            self.board_say(tab, said, cx);
        }
    }
}

#[cfg(test)]
#[path = "next_question_tests.rs"]
mod tests;
