//! Words that answer a question are typed once for the question that they were written for (`Request::SayIf`).
//!
//! A window that answers an agent of another computer over ssh is told nothing when the word back of its command is lost, and the command may have run: the words were typed, and the connection fell before
//! the command could say so. The person has the words back on the card and sends them again. The check of the count (`gate_input_checked`) lets them through where the agent has said nothing since, which is
//! so for a program that tells nothing of what it does with a line and for one that is busy and keeps the line for later, and they would be typed a second time. So the server remembers the words that it
//! typed for a count, and to the very same words for the very same count a little after it says `Ok`, as the first time did, and types nothing: they were typed, and that is what the sender asks.
//!
//! What it does not do: hold other words (a person who writes something else for the same question is heard), hold the keys of an answer (`Request::KeysIf`: a box that is ticked and ticked again presses the
//! same keys at the same count, and both are meant), or send anything again. A server that was replaced by another build of itself (`server_swap`) has forgotten what it typed.

use super::*;
use std::hash::{DefaultHasher, Hash, Hasher};

/// How long the words that were typed are remembered: past the time that a command waits for its word back over ssh, and for a command that was held up on the way and is let go late, as well as for the person
/// who looks at the card, reads that no word came back, and sends the words again. An agent that has not gone on by then has not taken them, and the same words are typed again.
pub(super) const TYPED_ONCE_FOR: Duration = Duration::from_secs(120);

/// What the words are, to tell the same words from others: a hash of them, so that a long line is not kept in memory.
pub(super) fn digest_of(text: &str, enter: bool) -> u64 {
    let mut hasher = DefaultHasher::new();
    (text, enter).hash(&mut hasher);
    hasher.finish()
}

/// The words that were last typed into a pane for a count: the count that they were written for (`PaneStatus::serial`), what they are (`digest_of`) and when.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct TypedFor {
    said: u64,
    words: u64,
    at: Instant,
}

/// What was typed into each pane for a count, lately: one entry for each pane, the latest, and none that is older than `TYPED_ONCE_FOR`.
#[derive(Debug, Default)]
pub(super) struct TypedOnce {
    panes: HashMap<u32, TypedFor>,
}

impl TypedOnce {
    /// Whether the words `words` (`digest_of`) are to be typed into `pane` for the count `said`: not where the very same words were typed into it for that very count less than `TYPED_ONCE_FOR` ago. Where they
    /// are to be, they are put down as typed in the same turn, so that two of them that come together are typed once, and `give_back` takes that away where they were not typed after all.
    pub(super) fn claim(&mut self, pane: u32, said: u64, words: u64, now: Instant) -> bool {
        self.panes.retain(|_, typed| now.saturating_duration_since(typed.at) < TYPED_ONCE_FOR);
        if self.panes.get(&pane).is_some_and(|typed| typed.said == said && typed.words == words) {
            return false;
        }
        self.panes.insert(pane, TypedFor { said, words, at: now });
        true
    }

    /// The words that `claim` put down were not typed (the pane is gone, or its program ended): the same words that are sent again are to be typed.
    pub(super) fn give_back(&mut self, pane: u32, said: u64, words: u64) {
        if self.panes.get(&pane).is_some_and(|typed| typed.said == said && typed.words == words) {
            self.panes.remove(&pane);
        }
    }
}

impl Server {
    /// Whether the words `words` (`digest_of`) are to be typed into `pane` for the count `said` now (`TypedOnce::claim`): asked where the typing guard has let them through, and answered with `Ok` and nothing
    /// typed where they are not.
    pub(super) fn claims_words(&self, pane: u32, said: u64, words: u64) -> bool {
        lock(&self.typed_once).claim(pane, said, words, Instant::now())
    }

    /// The words that `claims_words` let through were not typed after all (`TypedOnce::give_back`).
    pub(super) fn gives_back_words(&self, pane: u32, said: u64, words: u64) {
        lock(&self.typed_once).give_back(pane, said, words);
    }
}
