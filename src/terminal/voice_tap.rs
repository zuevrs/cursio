//! What a spoken conversation (`voice::turns`) takes from the pane of a Thread.
//!
//! A conversation reads the agent's reply from the events that the Thread is told, in the order it is told them, and it must be able to tell one run of the agent's program from the
//! next. The log of the Thread keeps neither (it is what the Thread IS, and a reply is not one thing in it), so the pane keeps a short tap for a conversation that asks for one:
//!
//! - the events that the Thread took since the window last looked, while a conversation listens to this pane (a pane that has none costs nothing);
//! - how often the agent's program ended, which is what tells a restarted agent from the one that was spoken to;
//! - what the line said of the one message that a conversation gave it (`Session::input_marked`), apart from the book of the typed messages (`sends`): a message that was spoken is
//!   never put back into the field, so nothing of the field is touched by it, and what the line says is read by the window that owns the conversation.

use super::*;
use crate::session::Outcome;

/// The most events that wait for the window's look. The window looks several times a second; a telling of a whole history again (a window that joined a Thread that was running)
/// is longer than this, and says so: what was kept is dropped and the tap begins with a `Reset`, which a conversation takes for a Thread that was told again from its start.
const MOST_TAPPED: usize = 2048;

#[derive(Default)]
pub(super) struct Tap {
    /// A conversation listens to this pane.
    on: bool,
    /// What the Thread took since the window last looked, oldest first.
    events: VecDeque<chat::Event>,
    /// How often the agent's program ended in this pane.
    restarts: u32,
    /// The one message that a conversation gave to the line, and what the line said of it once it did.
    sent: Option<(Attempt, Option<Outcome>)>,
}

impl Tap {
    /// The Thread took this event.
    pub(super) fn hear(&mut self, event: &chat::Event) {
        if matches!(event, chat::Event::Over) {
            self.restarts = self.restarts.wrapping_add(1);
        }
        if !self.on {
            return;
        }
        if self.events.len() >= MOST_TAPPED {
            self.events.clear();
            self.events.push_back(chat::Event::Reset);
        }
        self.events.push_back(event.clone());
    }

    /// The line said what became of a message.
    pub(super) fn settled(&mut self, attempt: Attempt, outcome: Outcome) {
        if let Some((followed, said)) = &mut self.sent
            && *followed == attempt
            && said.is_none()
        {
            *said = Some(outcome);
        }
    }
}

impl Terminal {
    /// A conversation listens to this pane, or has stopped. What was kept is let go of either way: it begins with what is told after.
    pub(crate) fn tap_for_voice(&mut self, on: bool) {
        self.tap.on = on;
        self.tap.events.clear();
        self.tap.sent = None;
    }

    /// What the Thread took since this was last asked, oldest first.
    pub(crate) fn take_tapped(&mut self) -> Vec<chat::Event> {
        self.tap.events.drain(..).collect()
    }

    /// How often the agent's program ended in this pane: a restart makes another agent of the same name.
    pub(crate) fn restarts(&self) -> u32 {
        self.tap.restarts
    }

    /// The message of `attempt` was given to the line by a conversation: what the line says of it is kept for the conversation, and nothing else is done with it.
    pub(crate) fn follow_spoken(&mut self, attempt: Attempt) {
        self.tap.sent = Some((attempt, None));
    }

    /// What the line said of the message that a conversation gave it, once it said.
    pub(crate) fn spoken_outcome(&self, attempt: Attempt) -> Option<Outcome> {
        self.tap.sent.filter(|(followed, _)| *followed == attempt).and_then(|(_, said)| said)
    }

    /// Whether a line typed or spoken now would go to the agent at once, and not be held anywhere to be sent later: the program of the pane has not ended, the pane has begun, the
    /// agent is not let go of or being signed in, the window shows the pane as it is, and the line to the server is up and answers. A conversation never hands words to a pane for
    /// which this is false: words that wait for a link are words that go later, when nobody means them to.
    pub(crate) fn takes_a_line_now(&self) -> bool {
        let up = matches!(self.session.condition(), crate::session::Condition::Up) && !self.session.is_quiet();
        #[cfg(all(test, feature = "offscreen"))]
        let up = up || LINK_PRETENDED_UP.with(std::cell::Cell::get);
        up && self.exited.is_none()
            && !matches!(self.link, Link::Waiting { .. })
            && !self.is_holding_for_wake()
            && !self.signing_in()
            && !self.replaying.get()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tap_that_nobody_asked_for_keeps_nothing_but_counts_the_restarts() {
        let mut tap = Tap::default();
        tap.hear(&chat::Event::Reset);
        tap.hear(&chat::Event::Over);
        assert!(tap.events.is_empty());
        assert_eq!(tap.restarts, 1);
    }

    #[test]
    fn a_tap_keeps_what_was_told_in_order() {
        let mut tap = Tap { on: true, ..Tap::default() };
        tap.hear(&chat::Event::Started);
        tap.hear(&chat::Event::Said { text: "one".into(), fresh: true });
        let kept: Vec<_> = tap.events.iter().cloned().collect();
        assert_eq!(kept, vec![chat::Event::Started, chat::Event::Said { text: "one".into(), fresh: true }]);
    }

    #[test]
    fn a_telling_longer_than_the_tap_begins_it_again_from_a_reset() {
        let mut tap = Tap { on: true, ..Tap::default() };
        for _ in 0..MOST_TAPPED + 5 {
            tap.hear(&chat::Event::Started);
        }
        assert_eq!(tap.events.front(), Some(&chat::Event::Reset), "what was cut is told as a Thread that was told again");
        assert!(tap.events.len() <= MOST_TAPPED);
    }

    #[test]
    fn what_the_line_says_of_a_message_is_kept_for_that_message_only_and_once() {
        let mut tap = Tap::default();
        let (ours, other) = (Attempt::next(), Attempt::next());
        tap.sent = Some((ours, None));
        tap.settled(other, Outcome::NotSent);
        assert_eq!(tap.sent, Some((ours, None)), "another message's news is not ours");
        tap.settled(ours, Outcome::Heard);
        tap.settled(ours, Outcome::NotSent);
        assert_eq!(tap.sent, Some((ours, Some(Outcome::Heard))), "the first word of the line stands");
    }
}
