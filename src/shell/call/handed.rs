//! A conversation that is listened to from the strip while the person has handed the screen to the app of the shared window.
//!
//! A conversation stands still when Cursio is not in front (`call_focus`): nothing is listened to behind the person's back. A person who handed the screen to the app that the agent works in (`Intent::Front`) is
//! in that app and not in Cursio, and still wants to talk to the agent: the way is the microphone on the strip over that app, which is in sight, takes no keyboard, and is the person's own press. That
//! press is the yes, and it stands only while all of this does: the screen is handed to the app (`Live::handed`), the strip that says so is up, the conversation is tied to the Thread in front of the window,
//! and the press is still open. Where any of it stops, the conversation is where it was left (paused if it listens by itself, with nothing open), and it is never gone on with by itself: the next listening is
//! the person's next press. Nothing here opens a microphone but the conversation's own, at the person's press, and nothing is heard for the agent from an app that the person has not handed the screen to.
//! The one conversation that needs no press is one that was already listening by itself when the person pressed "Switch to": it is carried over that press (`carried.rs`), and a press is only what it
//! falls back on.
//!
//! What the agent answers while the screen is handed over and the strip is up is said to the person who is there, once, with no press and no microphone (`call_attend`): they asked for the app by their own
//! "Switch to", and an answer that waited for a resume was never heard. The conversation stands as still after it as before, and the voice stops where the hand-over ends.

use super::*;
use crate::screen::attended_host::bridge::{Ending, Press, Stage};
use crate::screen::attended_ui as share;
use crate::shell::strip_voice::Going;
use std::sync::Arc;

impl Shell {
    /// Whether the conversation is tied to the pane that is in front of this window (the one the Thread in front is in).
    pub(super) fn call_seat_in_front(&self, cx: &App) -> bool {
        self.talk.seat.as_ref().is_some_and(|seat| self.workspace().as_ref() == Some(&seat.workspace) && seat.workspace.read(cx).voice_pane_in_front(seat.pane))
    }

    /// Whether a press of the strip's microphone for the share that `thread` holds is the person's yes to the conversation listening from there: a conversation that has begun and is tied to the Thread in front, and
    /// the person's hand-over of the screen to the app of the window that the share is of, with the strip up.
    pub(in crate::shell) fn call_can_be_handed_to(&self, thread: &str, cx: &App) -> bool {
        self.talk.turns.is_some()
            && self.talk.seat.as_ref().is_some_and(|seat| seat.intro.is_none())
            && self.call_thread_in_front(cx).as_deref() == Some(thread)
            && share::with(|ui| ui.handed_to(thread) && ui.live().is_some_and(|live| live.turned.is_none()))
    }

    /// Whether the conversation is listened to from the strip now: its press is open (the strip is lit by nothing else), the conversation has its seat, and the hand-over and the strip stand. It is asked at every beat and
    /// at every change of focus, so that a conversation whose hand-over is over is told, in that moment, that the person is not where it is.
    pub(in crate::shell) fn call_is_handed(&self) -> bool {
        let Some(press) = self.strip_call_press() else { return false };
        self.talk.seat.as_ref().is_some_and(|seat| seat.intro.is_none())
            && press.stage() == Stage::Open
            && share::with(|ui| ui.handed_to(press.thread()) && ui.live().is_some_and(|live| live.listening && live.turned.is_none()))
    }

    /// Whether the person is in the app that the screen was handed to, with the strip that says so up, for the Thread in front of this window that the conversation is tied to: their own "Switch to" is live and
    /// the strip is theirs. It is no press and no focus (`call_in_front`): nothing is listened to for it. It is asked at every beat, so that what depends on it follows the hand-over where it ends.
    fn call_is_attended(&self, cx: &App) -> bool {
        let Some(thread) = self.workspace().and_then(|workspace| workspace.read(cx).focused_thread_name()) else { return false };
        self.call_can_be_handed_to(&thread, cx)
    }

    /// Tells the conversation, when it changes, whether the person is in the app that the screen was handed to (`call_is_attended`). A conversation that stands still because the window was left reads the reply
    /// to a person who is there, once, with the microphone shut, and stops reading it where the hand-over ends (`Machine::attend`); everything else about the pause is as it was.
    pub(in crate::shell) fn call_attend(&mut self, cx: &mut Context<Self>) {
        let attended = self.call_is_attended(cx);
        let Some(seat) = self.talk.seat.as_mut() else { return };
        if seat.attended == attended {
            return;
        }
        seat.attended = attended;
        let now = self.call_clock();
        let Some(turns) = self.talk.turns.as_mut() else { return };
        let submission = turns.attend(attended, now);
        self.call_after(submission, now, cx);
    }

    /// Whether the conversation is one that is spoken to by holding or pressing a key and not by itself (`Mode::PushToTalk`).
    fn call_is_pushed(&self) -> bool {
        let now = self.call_clock();
        self.talk.turns.as_ref().and_then(|turns| turns.snapshot(now)).is_some_and(|snapshot| snapshot.mode != Mode::HandsFree)
    }

    /// The person pressed the strip's microphone while the screen is handed to the app of the window (`call_can_be_handed_to`): the strip is lit, which is what the conversation's focus follows from now on
    /// (`call_in_front`), and the conversation is asked to listen as the person would ask it with the window in front: a push to talk conversation begins the person's turn, one that listens by itself goes on
    /// listening. What it had kept of what was said before it stood still is the person's, as always, and is not sent by this.
    pub(in crate::shell) fn call_handed_begins(&mut self, press: &Arc<Press>, window: &mut Window, cx: &mut Context<Self>) {
        // The strip is lit first, by the answer of the window (`Press::opened`): a press that was ended while it waited, or whose share is gone, lights nothing and opens nothing.
        if !self.call_can_be_handed_to(press.thread(), cx) {
            press.closed();
            return;
        }
        if !press.opened() {
            return;
        }
        self.strip_talk = Some(Going::of_the_call(press.clone()));
        self.call_focus(window, cx);
        if self.call_is_pushed() {
            self.call_talk(true, window, cx);
        } else {
            self.call_panel_does(&CallPanelEvent::Resume, window, cx);
        }
    }

    /// The press of the strip's microphone that the conversation was listened to by is over: the person turned it off, or the hand-over, the strip or the share ended it. A person who turns it off in a push to talk
    /// conversation hands over what they said as one who lets the key go does; every other end gives up what was heard (the conversation keeps it for them to write over, as for any that stands still).
    /// The conversation is then where the person is not, unless they are in Cursio: it listens to nothing, and it is not gone on with by itself.
    pub(in crate::shell) fn call_handed_ends(&mut self, press: &Arc<Press>, how: Ending, window: &mut Window, cx: &mut Context<Self>) {
        if self.call_is_pushed() {
            // The release can arrive after a focus change and before the next
            // beat. A normal key-up would finalize the previous pane's audio.
            if how == Ending::Finish && self.call_can_be_handed_to(press.thread(), cx) {
                self.call_talk(false, window, cx);
            } else {
                self.call_do(window, cx, |turns, now| turns.cancel(now));
            }
        }
        self.strip_talk = None;
        press.closed();
        self.call_focus(window, cx);
    }
}
