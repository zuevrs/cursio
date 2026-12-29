//! The screen control of the Thread hears what is said in a conversation with its agent, and the Thread is told what came of it.
//!
//! A person who talks to an agent that works a window may tell it to stop, or may speak over it. The words go to the Thread's screen control first (`attended::Ears`, through `Turns::overhear`):
//! what it takes (a stop, a point at the error) is carried out as the person's own and is not also sent to the agent as a message, and talk to the agent holds the window back from it while it lasts.
//! The conversation hears whichever controller the host has installed when a word is said (`Ears::following`), and not the one of the moment it began: the person may begin it before they give a
//! window to the Thread, or go on with it after a share ended and another began. Where there is none, nothing hears the words and the conversation goes as it always did.
//!
//! The conversation's engine has no window and no Thread to tell, so what the screen control made of words that were for it waits in `Overheard` until the beat of the window tells the Thread of it
//! (`Shell::call_told`, the same line and the same question on the screen as for words that were typed: `ChatView::screen_heard`). Words that it would not carry out are told too, with the reason:
//! the person said them to a Thread that is showing a window, and silence would look like a voice that did not hear. Nothing here gives anything to anyone: a word asks, and the person's own hand
//! on the screen gives.

use super::*;
use crate::screen::attended::{Ears, Hearing, thread_name};
use crate::unpoisoned::Locked as _;
use crate::voice::turns::{CaptureId, Overhear};
use std::sync::{Arc, Mutex};

/// What the screen control made of words that were for it, with the Thread (the number of its entity) whose ears heard them, until the Thread is told.
pub(super) type Overheard = Arc<Mutex<Vec<(u64, Hearing)>>>;

/// The Thread's ears, as the conversation takes them.
struct ScreenEars {
    ears: Ears,
    /// The Thread whose ears these are, as the number that `thread_name` makes its name of.
    thread: u64,
    overheard: Overheard,
    onset: Arc<std::sync::atomic::AtomicBool>,
}

impl Overhear for ScreenEars {
    fn opened(&mut self, id: CaptureId, ago: std::time::Duration) {
        self.ears.opened(&opening(id), ago);
    }

    fn spoke(&mut self, id: CaptureId) {
        self.onset.store(true, std::sync::atomic::Ordering::Release);
        self.ears.spoke(&opening(id));
    }

    fn partial(&mut self, id: CaptureId, words: &str) {
        self.ears.partial(&opening(id), words);
    }

    fn said(&mut self, id: CaptureId, words: &str) -> bool {
        carry(&mut self.ears, self.thread, &self.overheard, &opening(id), words)
    }
}

/// The last `words` of the opening `opening` of the microphone, put to the ears of `thread`: words that go on as they always did leave nothing behind, and every other hearing waits to be told to
/// the Thread. Whether the words were taken, which is the one answer that the conversation reads.
fn carry(ears: &mut Ears, thread: u64, overheard: &Overheard, opening: &str, words: &str) -> bool {
    if words.trim().is_empty() {
        return false;
    }
    let hearing = ears.said(opening, words);
    let taken = !hearing.goes_on();
    if hearing != Hearing::Go {
        overheard.locked().push((thread, hearing));
    }
    taken
}

/// What is told to `thread`: the hearings of its own ears, in the order they came, and none that another Thread's ears heard. A conversation is held in one pane, whose Thread may have been replaced
/// since the words were said; what the screen control did for the Thread that heard them is no news of the one that stands there now.
fn told_to(heard: Vec<(u64, Hearing)>, thread: u64) -> Vec<Hearing> {
    heard.into_iter().filter(|(hearer, _)| *hearer == thread).map(|(_, hearing)| hearing).collect()
}

/// One opening of the microphone as the screen control is told of it: another talk, another name.
fn opening(id: CaptureId) -> String {
    format!("call-{}-{}", id.call().0, id.number())
}

impl Shell {
    /// What hears the conversation held in `pane` for the screen control of its Thread, or nothing where the pane has no Thread to say to. The ears are there whether or not the host has a controller
    /// yet: a window may be given to the Thread while the conversation goes on. A new conversation starts with nothing waiting to be told: what a conversation that is over left behind is not the news
    /// of this one.
    pub(super) fn call_ears(&mut self, workspace: &Entity<Workspace>, pane: PaneId, cx: &App) -> Option<Box<dyn Overhear>> {
        let (chat, _) = workspace.read(cx).voice_chat_to_say(pane, cx)?;
        let thread = chat.entity_id().as_u64();
        let overheard = Overheard::default();
        self.talk.overheard = overheard.clone();
        self.talk.onset = Arc::default();
        Some(Box::new(ScreenEars { ears: Ears::following(thread_name(thread)), thread, overheard, onset: self.talk.onset.clone() }))
    }

    /// The screen control of the Thread in `pane` is told whether its agent is at work, as the look at the Thread that the beat has just made has it. Where the agent is at rest, what the person says
    /// is the order that sets it to work, and holds nothing back; where it may be in motion, a person who speaks over it holds its window back (`attended::Controller::agent_works`). A missing binding
    /// must invalidate an earlier idle observation immediately, even while the old Thread is still in the pane.
    pub(super) fn call_works(&self, workspace: &Entity<Workspace>, pane: PaneId, look: &Look, cx: &App) {
        let Some((chat, _)) = workspace.read(cx).voice_chat_to_say(pane, cx) else { return };
        let working = look.binding.is_none() || look.facts.working || look.facts.queued > 0;
        Ears::following(thread_name(chat.entity_id().as_u64())).agent_works(working);
    }

    /// The Thread of the conversation in `pane` is told what the screen control made of the words it heard there since the last beat: a line of what was done or why not, and the question on the screen
    /// that words which wait for the person's hand ask (`ChatView::screen_heard`). Only the Thread whose ears heard the words is told.
    pub(super) fn call_told(&mut self, workspace: &Entity<Workspace>, pane: PaneId, cx: &mut Context<Self>) {
        let heard = std::mem::take(&mut *self.talk.overheard.locked());
        if heard.is_empty() {
            return;
        }
        let Some((chat, _)) = workspace.read(cx).voice_chat_to_say(pane, cx) else { return };
        for hearing in told_to(heard, chat.entity_id().as_u64()) {
            chat.update(cx, |chat, cx| {
                chat.screen_heard(&hearing, cx);
            });
        }
    }
}

#[cfg(test)]
mod tests {
    //! The words of a conversation through the real controller, the spoken front of the app and the Thread's ears, as far as the Thread is told: what is taken, what is refused and what waits is left
    //! in `Overheard` for the Thread, and a Thread that is not lent a window, or whose lease is over, or whose words are another Thread's, is told nothing. No microphone, no window of the system and
    //! no agent: the controller works over the stand-in screen of `attended::rig`.

    use super::*;
    use crate::screen::attended::{Authority, Scope, Signal};
    use crate::screen::attended_voice;
    use crate::testkit::screen::attended::{Element, Fake, Rig};

    const THREAD: &str = "thread-1";

    /// The ears of the Thread called `thread` (number `number`) over the rig's controller, and what is waiting to be told to it.
    fn heard_by(rig: &Rig, thread: &str, number: u64) -> (Ears, u64, Overheard) {
        (Ears::new(rig.controller.clone(), Arc::new(attended_voice::handle), thread), number, Overheard::default())
    }

    fn waiting(overheard: &Overheard) -> Vec<Hearing> {
        overheard.locked().iter().map(|(_, hearing)| hearing.clone()).collect()
    }

    #[test]
    fn an_empty_final_cannot_promote_a_partial_or_cross_threads() {
        let rig = Rig::new();
        let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
        let (mut ears, thread, queue) = heard_by(&rig, THREAD, 1);
        ears.opened("first", std::time::Duration::ZERO);
        ears.partial("first", "stop");
        assert!(!carry(&mut ears, thread, &queue, "first", "  "));
        assert_eq!(rig.controller.lease_of(THREAD), Some(grant.lease.clone()));
        assert!(waiting(&queue).is_empty());
        assert!(carry(&mut ears, thread, &queue, "second", "stop"));
        assert!(told_to(queue.locked().clone(), 2).is_empty());
        assert_eq!(told_to(queue.locked().clone(), thread).len(), 1);
    }

    #[test]
    fn before_the_go_every_word_goes_on_and_the_thread_is_told_nothing() {
        let rig = Rig::new();
        rig.open(THREAD);
        let (mut ears, number, overheard) = heard_by(&rig, THREAD, 1);
        for words in ["stop", "show me the error", "continue", "do it", "refactor the parser"] {
            assert!(!carry(&mut ears, number, &overheard, "c1", words), "{words}: nothing is lent, so the words are the agent's");
        }
        assert!(waiting(&overheard).is_empty(), "{:?}", waiting(&overheard));
        assert_eq!(rig.fake.pauses(), 0);
        assert!(rig.told().is_empty(), "{:?}", rig.told());
    }

    #[test]
    fn a_stop_is_taken_and_told_once_and_after_it_or_after_the_window_is_gone_the_words_go_on() {
        let rig = Rig::new();
        let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
        let (mut ears, number, overheard) = heard_by(&rig, THREAD, 1);
        assert!(carry(&mut ears, number, &overheard, "c1", "stop"), "a stop is the request, and no message to the agent");
        assert!(matches!(waiting(&overheard).as_slice(), [Hearing::Taken(told)] if told.reply["ok"] == true), "{:?}", waiting(&overheard));
        assert_eq!(rig.controller.lease_of(THREAD), None);
        assert_eq!(rig.look(THREAD, &grant)["code"], "revoked", "what the agent held is nothing now");
        // After the Stop nothing is lent, and what is said goes to the agent as it always did, with nothing left to be told.
        for words in ["stop", "show me the error", "do it"] {
            assert!(!carry(&mut ears, number, &overheard, "c1", words), "{words}");
        }
        assert_eq!(waiting(&overheard).len(), 1);
        // The window that was lent is gone: the same, and no word brings it back.
        rig.grant_for(THREAD, Authority::Do, 600_000);
        rig.controller.signal(Signal::WindowGone);
        assert_eq!(rig.controller.lease_of(THREAD), None);
        for words in ["stop", "show me the error", "continue"] {
            assert!(!carry(&mut ears, number, &overheard, "c1", words), "{words}");
        }
        assert_eq!(waiting(&overheard).len(), 1, "nothing was left to be told of the words after it");
        assert_eq!(rig.controller.lease_of(THREAD), None, "a word lends nothing");
    }

    #[test]
    fn a_refusal_is_told_once_and_a_stop_is_still_taken() {
        let rig = Rig::over(Fake::new("Fixture").with_element(Element::new("alert", "Build failed: 3 errors")));
        let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
        rig.look(THREAD, &grant);
        rig.controller.signal(Signal::ManualInput);
        let (mut ears, number, overheard) = heard_by(&rig, THREAD, 1);
        assert!(carry(&mut ears, number, &overheard, "c1", "show me the error"), "the call must not submit the refused request");
        assert!(matches!(waiting(&overheard).as_slice(), [Hearing::Refused { code, .. }] if code == "paused"), "{:?}", waiting(&overheard));
        assert!(rig.fake.shown().is_empty(), "a held window is not pointed at");
        assert!(carry(&mut ears, number, &overheard, "c1", "stop"));
        assert_eq!(waiting(&overheard).len(), 2);
        assert_eq!(rig.controller.lease_of(THREAD), None);
    }

    #[test]
    fn words_that_wait_for_the_persons_hand_are_taken_and_told_with_what_they_wait_for_and_work_nothing() {
        let rig = Rig::new();
        let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
        let frame = rig.look(THREAD, &grant)["frame"].clone();
        assert_eq!(rig.click(THREAD, &grant, &frame, "Save")["ok"], true);
        // The Thread was lent a window again, for looking only: the steps it had are kept, and the words to do them again ask for the right to work, which only the person gives.
        rig.controller.signal(Signal::Stop);
        rig.controller.grant(THREAD, "w1", Scope::Window, Authority::View, 600_000).expect("a lease only to look");
        let before = rig.controller.state(THREAD);
        let (mut ears, number, overheard) = heard_by(&rig, THREAD, 1);
        assert!(carry(&mut ears, number, &overheard, "c1", "replay on the new build"));
        let heard = waiting(&overheard);
        let Some(Hearing::Taken(told)) = heard.first() else { panic!("the words were for the screen: {heard:?}") };
        let needs = told.needs().expect("what is waited for");
        assert_eq!(needs["authority"]["level"], "do");
        assert_eq!(needs["authority"]["given"], "on_screen", "it is given on the screen and nowhere else");
        assert_eq!(rig.controller.state(THREAD), before, "asking is not doing, and a word does not lend");
        assert_eq!(rig.fake.clicks(), ["Save"], "nothing was worked");
    }

    #[test]
    fn what_another_thread_says_is_nothing_to_the_thread_that_was_lent_the_window() {
        let rig = Rig::new();
        let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
        rig.open("thread-2");
        let (mut ears, number, overheard) = heard_by(&rig, "thread-2", 2);
        for words in ["stop", "what is that button for", "show me the error"] {
            assert!(!carry(&mut ears, number, &overheard, "c1", words), "{words}: not the Thread that holds it");
        }
        assert!(waiting(&overheard).is_empty());
        assert_eq!(rig.controller.lease_of(THREAD), Some(grant.lease.clone()), "the other Thread's words neither stop nor hold it");
        assert_eq!(rig.look(THREAD, &grant)["ok"], true);
        assert_eq!(rig.fake.pauses(), 0);
    }

    #[test]
    fn what_a_thread_that_is_gone_from_the_pane_heard_is_not_told_to_the_one_that_stands_there_now() {
        let held = Hearing::Refused { code: "paused".to_string(), reason: "it is held".to_string() };
        let other = Hearing::Refused { code: "busy".to_string(), reason: "another Thread has it".to_string() };
        let heard = vec![(5, held.clone()), (6, other.clone()), (5, other.clone())];
        assert_eq!(told_to(heard.clone(), 5), [held, other.clone()], "its own, in the order they came");
        assert_eq!(told_to(heard.clone(), 6), [other]);
        assert!(told_to(heard, 7).is_empty(), "a Thread that heard nothing is told nothing");
    }

    #[test]
    fn nothing_said_and_talk_to_the_agent_leave_nothing_to_be_told() {
        // Silence is nothing to hear, and talk to the agent goes on to it and holds the window back, which is no news of its own: the person is talking, and the window waits.
        let rig = Rig::new();
        let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
        let (mut ears, number, overheard) = heard_by(&rig, THREAD, 1);
        assert!(!carry(&mut ears, number, &overheard, "c1", "  "), "nothing said is nothing to hear");
        assert!(waiting(&overheard).is_empty());
        assert!(!carry(&mut ears, number, &overheard, "c1", "what is that button for"), "talk to the agent goes on");
        assert!(waiting(&overheard).is_empty(), "and holds the window back without a line of its own");
        assert_eq!(rig.look(THREAD, &grant)["code"], "paused");
    }
}
