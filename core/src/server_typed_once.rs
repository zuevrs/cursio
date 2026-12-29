//! Input that has an intent is carried out once for it (`Request::SayIf`, `Request::KeysIf`).
//!
//! A window that answers an agent of another computer over ssh is told nothing when the word back of its command is lost, and the command may have run: the words were typed, or the keys pressed, and the
//! connection fell before the command could say so. The window sends it again (a press that was kept for the computer, words that the person sends once more from the card), and the check of the count
//! (`gate_input_checked`) lets it through where the agent has said nothing since, which is so for a program that tells nothing of what it does with a line and for one that has not got to it yet: it would
//! be typed or pressed a second time. So the window names each reply and each press that a person makes with a number of its own (`intent`), the same for every time that the very same one is sent again
//! and another for the next that the person makes, and the server remembers the intents that it carried out, with the pane and the count that they were for. An input of an intent that was carried out for
//! that count a little before is answered `Ok`, as the first time was, and nothing is done: it was done, and that is what the sender asks.
//!
//! What this is not: a hold on words. The number is made by the window out of nothing that the person wrote, and the server keeps no words and nothing made of them, so two replies of the very same words and
//! two presses of the very same keys, which are two things that the person did, are two intents and both are carried out. Input with no intent is carried out each time, as it always was. A server that
//! was replaced by another build of itself (`server_swap`) has forgotten what it did, and the count that a window holds an input to is the count of the server that told it (`control::said_token`), so what
//! is sent again to a server that was started anew is refused as the count of another.
//!
//! Nothing is locked while anything is written or waited for: the memory is a short list under a lock of its own, taken for a moment where the typing guard has let an input through and again where it
//! ended badly.

use super::*;
use std::collections::VecDeque;

/// How long an intent that was carried out is remembered: past the time that a command waits for its word back over ssh, past a command that was held up on the way and is let go late, and past the time
/// that a computer that could not be reached is out of reach before the window sends again what it kept. An agent that has said nothing for longer than that, of an input that went in, is not one that waits
/// for the very same thing, so the intent is let go.
pub(super) const DONE_FOR: Duration = Duration::from_secs(30 * 60);

/// The most intents that are remembered, the oldest going first: a server that is answered a great many replies in `DONE_FOR` keeps a short list and not a growing one.
pub(super) const MOST_DONE: usize = 512;

/// One input that was carried out: into which pane, as which intent, for which count of what the agent had said (`PaneStatus::serial`), and when.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Done {
    pane: u32,
    intent: u64,
    said: u64,
    at: Instant,
}

/// The inputs that were carried out lately, oldest first, none that is older than `DONE_FOR`, and no more than `MOST_DONE`.
#[derive(Debug, Default)]
pub(super) struct TypedOnce {
    done: VecDeque<Done>,
}

impl TypedOnce {
    /// Whether the input of `intent` is to be carried out in `pane` for the count `said`: not where it was carried out for that very count less than `DONE_FOR` ago. Where it is to be, it is put down as done in
    /// the same turn, so that two of it that come together are carried out once, and `give_back` takes that away where it was not carried out after all.
    pub(super) fn claim(&mut self, pane: u32, intent: u64, said: u64, now: Instant) -> bool {
        while self.done.front().is_some_and(|front| now.saturating_duration_since(front.at) >= DONE_FOR) {
            self.done.pop_front();
        }
        if self.done.iter().any(|done| done.pane == pane && done.intent == intent && done.said == said) {
            return false;
        }
        if self.done.len() >= MOST_DONE {
            self.done.pop_front();
        }
        self.done.push_back(Done { pane, intent, said, at: now });
        true
    }

    /// What `claim` put down was not carried out (the pane is gone, or its program ended): the very same input, sent again, is to be.
    pub(super) fn give_back(&mut self, pane: u32, intent: u64, said: u64) {
        self.done.retain(|done| !(done.pane == pane && done.intent == intent && done.said == said));
    }
}

impl Server {
    /// Whether the input of `intent` is to be carried out in `pane` for the count `said` now (`TypedOnce::claim`): asked where the typing guard has let it through, and answered with `Ok` and nothing
    /// done where it is not.
    pub(super) fn claims_intent(&self, pane: u32, intent: u64, said: u64) -> bool {
        lock(&self.typed_once).claim(pane, intent, said, Instant::now())
    }

    /// The input that `claims_intent` let through was not carried out after all (`TypedOnce::give_back`).
    pub(super) fn gives_back_intent(&self, pane: u32, intent: u64, said: u64) {
        lock(&self.typed_once).give_back(pane, intent, said);
    }
}
