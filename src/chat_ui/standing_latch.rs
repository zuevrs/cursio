//! Where the note of an assistant's Thread is on its way to the agent, with nothing of the window in it (`standing.rs` holds it to the Thread).
//!
//! The window answers at each frame, until the note has gone, what the note is (`Workspace::standing_of`). The note is put in front of the next message when the person says words (`take_up`), and from
//! then on it stands among the words that wait to go (the `prelude` that the Thread holds): a message that is held until the agent is up, or one that the agent refused, leaves it there. Until a message has
//! really taken it, what it says is what the window says now, so that a decision that was taken back since the person pressed Return is not told. When it is gone from the words, a message took it: that is
//! the one moment in which the window is told that what the note said was told (`StandingNote::sent`), and it is told once.

use crate::assistant_memory::context::ThreadProfile;
use gpui_kit::App;
use std::rc::Rc;

/// What the window answers when the Thread asks whose it is: the words of the note and what to do once they have gone with a message (the window marks what they told of the decisions as told).
#[derive(Clone)]
pub struct StandingNote {
    pub words: String,
    /// The full note and its memory-only body share one delivery receipt.
    pub profile: Option<(ThreadProfile, String)>,
    pub sent: Option<Rc<dyn Fn(&mut App)>>,
}

#[cfg(test)]
impl StandingNote {
    /// A note that has nothing to do once it has gone.
    pub fn of(words: impl Into<String>) -> StandingNote {
        StandingNote { profile: None, words: words.into(), sent: None }
    }
}

/// The note of one Thread, from the window's last answer to the message that took it.
#[derive(Default)]
pub(super) struct Latch {
    /// The window's answer at the last look, while the note has not gone.
    note: Option<StandingNote>,
    /// The note stands among the words that go in front of the next message.
    taken: bool,
    /// Stop polling between sends. Dispatch may discover a new recipient or saved profile.
    gone: bool,
    delivered: Option<ThreadProfile>,
    flight: Option<crate::session::Attempt>,
}

fn same_thread(old: &ThreadProfile, now: &ThreadProfile) -> bool {
    old.recipient == now.recipient && old.generation == now.generation
        && (old.binding.is_none() || old.binding == now.binding)
}

impl StandingNote {
    /// Keep the protocol envelope so commands bypass this note and replay
    /// still displays only the user's message.
    fn delta(mut self, previous: &ThreadProfile) -> Option<Self> {
        let (now, body) = self.profile.as_ref()?;
        if !same_thread(previous, now) || previous.role != now.role { return Some(self) }
        self.words = now.delta(previous, &self.words, body)?;
        Some(self)
    }
}

impl Latch {
    pub(super) fn track(&mut self, attempt: crate::session::Attempt, prelude: &Option<String>) -> bool {
        if self.taken && self.flight.is_none() && prelude.is_none() {
            self.flight = Some(attempt);
            return true;
        }
        false
    }

    pub(super) fn waiting(&mut self, receipt: impl FnOnce(crate::session::Attempt) -> Option<bool>) -> bool {
        let Some(attempt) = self.flight else { return false };
        let Some(taken) = receipt(attempt) else { return true };
        self.flight = None;
        if !taken {
            *self = Self { delivered: self.delivered.take(), ..Self::default() };
        }
        false
    }


    /// Stop frame polling after delivery. Dispatch still checks saved edits.
    pub(super) fn is_done(&self) -> bool {
        self.gone
    }

    /// A look at the window's answer `answer`, with the words that stand in front of the next message (`prelude`). Before the note is taken up the answer is what it is. While it waits among the
    /// words, the answer is what it says now, put in the place of what stood there, and none (the Thread is no assistant's any more) takes it back out. When the words that stand there are none, a
    /// message took it, and what is to be done now is given back, once.
    pub(super) fn look(&mut self, answer: Option<StandingNote>, prelude: &mut Option<String>) -> Option<Rc<dyn Fn(&mut App)>> {
        let current = answer.as_ref().and_then(|note| note.profile.as_ref()).map(|(profile, _)| profile);
        // Delivery can be acknowledged on the first frame after a compaction
        // or a pane replacement. Never run the old callback for that frame.
        if self.taken && prelude.is_none()
            && let Some((sent, _)) = self.note.as_ref().and_then(|note| note.profile.as_ref())
            && !current.is_some_and(|now| same_thread(sent, now))
        {
            *self = Self::default();
        }
        if self.flight.is_some() { return None }
        if self.taken && prelude.is_none() {
            self.gone = true;
            self.taken = false;
            let note = self.note.take()?;
            self.delivered = note.profile.map(|(mut sent, _)| {
                if sent.binding.is_none() { sent.binding = current.and_then(|now| now.binding.clone()); }
                sent
            });
            return note.sent;
        }
        if self.gone && current.is_none() { return None }
        if let (Some(previous), Some(now)) = (&mut self.delivered, current)
            && same_thread(previous, now) && previous.binding.is_none()
        {
            previous.binding.clone_from(&now.binding);
        }
        let answer = match (&self.delivered, answer) {
            (Some(previous), Some(note)) => note.delta(previous),
            (_, answer) => answer,
        };
        if self.gone && answer.is_none() { return None }
        self.gone = false;
        if !self.taken {
            self.note = answer;
            return None;
        }
        if prelude.as_deref() == self.note.as_ref().map(|note| note.words.as_str()) {
            *prelude = answer.as_ref().map(|note| note.words.clone());
            self.taken = answer.is_some();
            self.note = answer;
        }
        None
    }

    /// The Thread is about to say words: where nothing else of the window's goes in front of them, the note does, once.
    pub(super) fn take_up(&mut self, prelude: &mut Option<String>) {
        if self.taken || self.gone || prelude.is_some() {
            return;
        }
        if let Some(note) = self.note.as_ref() {
            self.taken = true;
            *prelude = Some(note.words.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profiled(generation: u64, body: &str) -> StandingNote {
        let profile = ThreadProfile { recipient: "Mira".into(), binding: Some("session".into()), generation,
            role: "editor".into(), rules: String::new(), revision: body.into() };
        StandingNote {
            words: crate::acp::standing_note_with("Mira", "editor", body),
            profile: Some((profile, body.into())),
            sent: Some(Rc::new(|_| {})),
        }
    }

    #[test]
    fn memory_changes_do_not_repeat_the_role_and_a_new_generation_rearms_once() {
        let (mut latch, mut prelude) = (Latch::default(), None);
        for (generation, body, role) in [(0, "One", true), (0, "Two", false), (1, "Two", true)] {
            let note = profiled(generation, body);
            latch.look(Some(note.clone()), &mut prelude);
            latch.take_up(&mut prelude);
            assert_eq!(crate::chat_restart::take_prelude(&mut prelude, "/compact"), "/compact");
            let input = crate::chat_restart::take_prelude(&mut prelude, "request");
            assert!(input.contains(body));
            assert_eq!(input.contains("editor"), role);
            assert_eq!(crate::chat_restart::displayed_user_text(&input), "request");
            let attempt = crate::session::Attempt::next();
            assert!(latch.track(attempt, &prelude));
            assert!(!latch.waiting(|id| (id == attempt).then_some(true)));
            assert!(latch.look(Some(note.clone()), &mut prelude).is_some());
            latch.look(Some(note), &mut prelude);
            latch.take_up(&mut prelude);
            assert!(prelude.is_none());
        }
    }

    #[test]
    fn a_stale_attempt_cannot_acknowledge_a_new_generation_or_recipient() {
        let (mut latch, mut prelude) = (Latch::default(), None);
        latch.look(Some(profiled(0, "old")), &mut prelude);
        latch.take_up(&mut prelude);
        prelude.take();
        let old = crate::session::Attempt::next();
        assert!(latch.track(old, &prelude));
        assert!(latch.waiting(|_| None));
        assert!(latch.look(Some(profiled(1, "new")), &mut prelude).is_none());
        latch.take_up(&mut prelude);
        assert!(prelude.take().unwrap().contains("new"));
        let new = crate::session::Attempt::next();
        assert!(latch.track(new, &prelude));
        assert!(latch.waiting(|id| (id == old).then_some(true)));
        assert!(!latch.waiting(|id| (id == new).then_some(true)));
        let mut other = profiled(1, "replacement");
        other.profile.as_mut().unwrap().0.binding = Some("replacement".into());
        assert!(latch.look(Some(other), &mut prelude).is_none());
        latch.take_up(&mut prelude);
        assert!(prelude.take().unwrap().contains("replacement"));
    }

    #[test]
    fn a_failed_attempt_rearms_with_the_current_recipient_and_a_late_result_is_ignored() {
        let (mut latch, mut prelude) = (Latch::default(), None);
        latch.look(Some(doing("first")), &mut prelude);
        latch.take_up(&mut prelude);
        let first = crate::session::Attempt::next();
        assert!(!latch.track(first, &prelude));
        prelude.take();
        assert!(latch.track(first, &prelude));
        assert!(latch.waiting(|_| None));
        assert!(!latch.waiting(|_| Some(false)));
        assert!(latch.look(Some(doing("second")), &mut prelude).is_none());
        latch.take_up(&mut prelude);
        assert_eq!(prelude.take().as_deref(), Some("second"));
        let retry = crate::session::Attempt::next();
        assert!(latch.track(retry, &prelude));
        assert!(latch.waiting(|id| (id == first).then_some(true)));
        assert!(!latch.waiting(|id| (id == retry).then_some(true)));
        assert!(latch.look(None, &mut prelude).is_some());
        assert!(latch.look(None, &mut prelude).is_none());
    }

    /// A note with something to do once it has gone.
    fn doing(words: &str) -> StandingNote {
        StandingNote { profile: None, words: words.to_string(), sent: Some(Rc::new(|_: &mut App| {})) }
    }

    #[test]
    fn a_note_that_nothing_took_is_what_the_window_says_at_each_look_and_is_not_in_the_words() {
        let (mut latch, mut prelude) = (Latch::default(), None);
        assert!(latch.look(Some(StandingNote::of("one")), &mut prelude).is_none());
        assert!(latch.look(Some(StandingNote::of("two")), &mut prelude).is_none());
        assert_eq!(prelude, None, "it is put among the words when the person says some, and not before");
        latch.take_up(&mut prelude);
        assert_eq!(prelude.as_deref(), Some("two"), "what the window said last");
        assert!(!latch.is_done());
    }

    #[test]
    fn a_thread_that_is_no_assistants_is_never_given_a_note() {
        let (mut latch, mut prelude) = (Latch::default(), None);
        assert!(latch.look(None, &mut prelude).is_none());
        latch.take_up(&mut prelude);
        assert_eq!(prelude, None);
    }

    #[test]
    fn a_note_that_waits_among_the_words_is_made_again_from_what_the_window_says_now() {
        let (mut latch, mut prelude) = (Latch::default(), None);
        latch.look(Some(StandingNote::of("with the rule")), &mut prelude);
        latch.take_up(&mut prelude);
        // A message that waits for the agent leaves the note where it stands, and what the person decided changed meanwhile.
        assert!(latch.look(Some(StandingNote::of("without it")), &mut prelude).is_none());
        assert_eq!(prelude.as_deref(), Some("without it"));
        assert!(!latch.is_done(), "no message has taken it");
    }

    #[test]
    fn a_note_that_waits_leaves_the_words_when_the_thread_is_no_assistants_any_more_and_may_come_back() {
        let (mut latch, mut prelude) = (Latch::default(), None);
        latch.look(Some(StandingNote::of("note")), &mut prelude);
        latch.take_up(&mut prelude);
        assert!(latch.look(None, &mut prelude).is_none());
        assert_eq!(prelude, None, "nothing says whose Thread it is: the words go as they are");
        latch.look(Some(StandingNote::of("note again")), &mut prelude);
        latch.take_up(&mut prelude);
        assert_eq!(prelude.as_deref(), Some("note again"), "and it is taken up again for the next words");
    }

    #[test]
    fn what_a_message_took_gives_the_window_its_word_once_and_the_note_is_not_told_again() {
        let (mut latch, mut prelude) = (Latch::default(), None);
        latch.look(Some(doing("note")), &mut prelude);
        latch.take_up(&mut prelude);
        assert!(latch.look(Some(doing("note")), &mut prelude).is_none(), "it still waits among the words: nothing is told to the window");
        // The words went with a message: nothing stands in front of the next any more.
        prelude = None;
        assert!(latch.look(Some(doing("note")), &mut prelude).is_some(), "the window is told that it went");
        assert!(latch.is_done());
        assert!(latch.look(Some(doing("note")), &mut prelude).is_none(), "once");
        latch.take_up(&mut prelude);
        assert_eq!(prelude, None, "and the next words go as they are");
    }

    #[test]
    fn a_note_that_has_nothing_to_do_once_it_went_gives_nothing_back_but_is_done() {
        let (mut latch, mut prelude) = (Latch::default(), None);
        latch.look(Some(StandingNote::of("note")), &mut prelude);
        latch.take_up(&mut prelude);
        prelude = None;
        assert!(latch.look(Some(StandingNote::of("note")), &mut prelude).is_none());
        assert!(latch.is_done());
    }

    #[test]
    fn words_of_the_windows_own_that_stand_in_front_are_theirs_and_the_note_waits_for_the_next_words() {
        let (mut latch, mut prelude) = (Latch::default(), Some("a pointer to the brief".to_string()));
        latch.look(Some(StandingNote::of("note")), &mut prelude);
        latch.take_up(&mut prelude);
        assert_eq!(prelude.as_deref(), Some("a pointer to the brief"), "the note does not take their place");
        assert!(latch.look(Some(StandingNote::of("note")), &mut prelude).is_none());
        // Their words went with a message; the note was never taken, so nothing is told to the window.
        prelude = None;
        assert!(latch.look(Some(doing("note")), &mut prelude).is_none());
        assert!(!latch.is_done());
        latch.take_up(&mut prelude);
        assert_eq!(prelude.as_deref(), Some("note"), "it goes with the next words");
    }
}
