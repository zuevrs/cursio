//! What the card of a side says while it works, as data (`build245_side_ask_states`: «не понятно работает ли нет когда отправляешь сообщение»): the
//! words that stand in its field and the round button at the end of it, for each state the side is in. The window reads these and draws them; nothing
//! here touches a pane, so each state a person can see is a test of data.
//!
//! The card is quiet at rest and answers the moment a question goes: the field empties and says it waits, the arrow becomes the square that ends the
//! question, and (in `live`) one dim line under the question says what the side does, with its time. A question that is typed while another is on its
//! way waits its turn, and the field says so.

use super::phase::Phase;
use crate::chat::Item;

/// What the field says while it waits for a question.
pub(super) const ASK: &str = tr_const!("Ask on the side");
/// What the field says from the moment a question has gone until the answer is over.
pub(super) const WAITING: &str = tr_const!("Waiting for the answer\u{2026}");
/// What the field says while a second question is already waiting for its turn: short, because the field is a card's width.
pub(super) const NEXT_WAITS: &str = tr_const!("Next question waits\u{2026}");

/// The round button at the end of the field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Button {
    /// The arrow, dim while nothing is written and lit when there are words to send (`lit`).
    Send { lit: bool },
    /// The square, which ends the question that is on its way; `stopping` from the press until the program has ended the turn.
    Stop { stopping: bool },
}

/// What the field and its button say in one frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Say {
    pub placeholder: &'static str,
    pub button: Button,
}

/// What the card knows when it says it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Facts {
    /// A question has gone to the side from the card's own field and its turn is not over (kept from the press, so that the card answers before the
    /// program has said a word).
    pub went: bool,
    /// A question is in the side's log and its turn has no end yet (`turn_open`): it went by another door than the field (the `Try again` of a failed
    /// turn), and the program has not yet said that it works.
    pub open: bool,
    /// A second question waits for its turn.
    pub queued: bool,
    /// There are words in the field.
    pub words: bool,
    /// Stop was pressed and the turn is not yet over.
    pub stopping: bool,
}

/// Whether an answer is on its way: the side says so, or a question has gone to it (`went`, `open`) or waits for its turn (`queued`) that it has not yet
/// answered or failed. A side that is opening or has failed has no answer on its way, whatever the card remembers.
pub(super) fn busy(phase: &Phase, facts: &Facts) -> bool {
    match phase {
        Phase::Asking => true,
        Phase::Ready => facts.went || facts.open || facts.queued,
        Phase::Starting | Phase::Failed(_) => false,
    }
}

/// What the field and the button say. While an answer is on its way a field with nothing in it has the square (it is the one thing to do), and a
/// field with words keeps the arrow: that question waits its turn.
pub(super) fn say(phase: &Phase, facts: Facts) -> Say {
    let on_its_way = busy(phase, &facts);
    let placeholder = match (on_its_way, facts.queued) {
        (false, _) => tr!(ASK),
        (true, false) => tr!(WAITING),
        (true, true) => tr!(NEXT_WAITS),
    };
    let button = if on_its_way && !facts.words { Button::Stop { stopping: facts.stopping } } else { Button::Send { lit: facts.words } };
    Say { placeholder, button }
}

/// Whether the answer to the last question has begun: the agent has said a word since the last question that is not waiting (a question that waits is
/// written after the answer that it waits for). The line that says the side works goes at that word, which is the answer's own sign of life.
pub(super) fn answering(items: &[Item]) -> bool {
    items.iter().rev().take_while(|item| !matches!(item, Item::User { queued: false, .. })).any(|item| matches!(item, Item::Said(_)))
}

/// Whether the last question that is not waiting has been taken into the log and its turn has not ended: the footer that a turn leaves is what ends it.
/// A log with no question, or whose last question has its footer, has no turn that is open.
pub(super) fn turn_open(items: &[Item]) -> bool {
    for item in items.iter().rev() {
        match item {
            Item::Footer { .. } => return false,
            Item::User { queued: false, .. } => return true,
            _ => {}
        }
    }
    false
}

/// The words of the last question that was asked in the side, whether or not it has begun: what `Try again` asks once more.
pub(super) fn last_question(items: &[Item]) -> Option<&str> {
    items.iter().rev().find_map(|item| match item {
        Item::User { text, .. } if !text.trim().is_empty() => Some(text.as_str()),
        _ => None,
    })
}

/// How long a question may go with no answer before the card says so.
pub(super) const NO_ANSWER_AFTER: std::time::Duration = std::time::Duration::from_secs(60);

/// What the card says under the question once `NO_ANSWER_AFTER` has gone by with no word of the answer.
pub(super) const NO_ANSWER: &str = tr_const!("No answer yet");

/// Whether a question of the person waits for its turn behind the one that is on its way.
pub(super) fn queued(items: &[Item]) -> bool {
    items.iter().any(|item| matches!(item, Item::User { queued: true, .. }))
}

/// Whether a turn has ended since the question went, which was when the log had `since` items: the footer that a turn leaves is written after it.
/// It tells a card that missed the side saying that it worked (a turn that was over between two looks) that the answer is not on its way any more.
pub(super) fn ended_since(items: &[Item], since: usize) -> bool {
    items.iter().skip(since).any(|item| matches!(item, Item::Footer { .. }))
}
