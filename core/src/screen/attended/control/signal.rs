//! What the native layers and the voice tell the controller: a small door with no platform type in it, no place on the screen and no word of what was said.
//!
//! The person's own hands and voice come first. A hand on the mouse or the keyboard, a window that lost the keyboard, a question put to the Thread, all hold the
//! lease back and have the backend drop what it had queued; a second Escape in quick succession, the stop word or the stop button takes the lease away; going on
//! is the person's and the window is looked at again first. None of this asks the agent anything, and none of it can be done by the agent: only the host calls it.
//! A yes to a risky action is not here on purpose: it is a click on the screen's own question (`Controller::approve`), never a word or a key.

use super::{Asker, Caller, Controller, Desk, Ended, Op, Pause, Request};
use crate::unpoisoned::Locked as _;

/// The longest between two Escapes that are one double Escape.
pub const DOUBLE_ESC_MS: u64 = crate::screen::attended_guard::DOUBLE_ESCAPE_MS;

/// What happened that the lease must hear of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Signal {
    /// The person used the mouse or the keyboard. Never what the backend sent itself: it marks its own input, and the monitor that tells this leaves the marked out.
    ManualInput,
    /// The window under the lease lost the keyboard, or another app came in front.
    FocusLost,
    /// The person said something to the Thread that holds the lease: a question, or a correction. What they said is not here.
    Question { thread: String },
    /// An Escape of the person's. One is the app's own; two within `DOUBLE_ESC_MS` take the lease away.
    Escape,
    /// The stop button or the stop word: the lease is over.
    Stop,
    /// The go-on button or word: the window is looked at again and the agent is let look.
    Resume,
    /// The window under the lease is gone (closed, or another one now): the lease is over.
    WindowGone,
    /// The platform counted two Escapes of the person's and took the lease back itself, as the Mac's takeover does: it hears the keys and the controller does not. The lease is over,
    /// and it is told as a double Escape; it is taken away as firmly as by the stop button, and no less.
    EscapeTwice,
}

impl Desk {
    /// During the platform check the original pause still stands. Fence its reply and any
    /// words captured before this interruption, without emitting a second hold.
    pub(super) fn interrupt_resume(&mut self, thread: Option<&str>, now: u64) -> bool {
        if self.acting == Some(self.epoch)
            && let Some(lease) = self.lease.as_mut()
            && lease.pause.is_some()
            && thread.is_none_or(|owner| owner == lease.thread)
        {
            lease.held_ms = now;
            self.epoch += 1;
            return true;
        }
        false
    }
}

impl Controller {
    pub(in crate::screen) fn follow_conversation(&self) {
        self.desk.locked().conversational = true;
    }

    pub(in crate::screen) fn discard_plan(&self, thread: &str, lease: &str) {
        let mut desk = self.desk.locked();
        if desk.lease.as_ref().is_some_and(|l| l.id == lease) { desk.discard_plan(thread); }
        drop(desk);
        self.flush();
    }

    /// Tells the controller what happened on the person's side. It returns whether the lease was changed by it: a signal that finds no lease, or one that is
    /// already held back, changes nothing and costs nothing, so a monitor may send every input it sees. The words and the stop are met a moment more: while a yes is being made (`yes_begins`)
    /// they are kept for the lease that it makes, which a question holds back from the start and a stop does not let begin.
    pub fn signal(&self, signal: Signal) -> bool {
        let changed = match signal {
            Signal::ManualInput => self.hold_for("manual input", Pause::Manual, None),
            Signal::FocusLost => self.hold_for("focus lost", Pause::Focus, None),
            Signal::Question { thread } => {
                let mut desk = self.desk.locked();
                if desk.conversational {
                    if desk.discard_plan(&thread) {
                        crate::screen::attended_guard::controls::local_input(true, false);
                        true
                    } else { false }
                } else {
                    desk.hold_the_making(&thread);
                    drop(desk);
                    self.hold_for("a question", Pause::Question, Some(&thread))
                }
            }
            Signal::Escape => self.escape(),
            Signal::Stop => self.take_away("stop", Ended::Stopped),
            Signal::WindowGone => self.take_away("window gone", Ended::WindowGone),
            Signal::EscapeTwice => self.take_away("double Escape", Ended::Escape),
            Signal::Resume => self.go_on(),
        };
        self.flush();
        changed
    }

    /// Holds the live lease back for `why`, if it is live and not held back already, and if `only` is given, only when it is that Thread's.
    fn hold_for(&self, what: &str, why: Pause, only: Option<&str>) -> bool {
        let now = self.now();
        let thread = {
            let mut desk = self.desk.locked();
            desk.expire(now);
            let Some(lease) = desk.lease.as_ref() else { return false };
            if lease.pause.is_some() || only.is_some_and(|thread| thread != lease.thread) {
                desk.interrupt_resume(only, now);
                return false;
            }
            let thread = lease.thread.clone();
            desk.hold(why, now);
            thread
        };
        // The adapter can still be walking the element tree. Cancel the press before the log touches disk.
        self.tell_adapter("pause", &Asker::new(thread, Caller::Person));
        (self.log)(&format!("attended: held back ({what})"));
        true
    }

    /// Takes the lease away: the backend is told to drop what it had queued, and what was asked of the person is not asked any more.
    fn take_away(&self, what: &str, why: Ended) -> bool {
        let now = self.now();
        let ended = {
            let mut desk = self.desk.locked();
            desk.expire(now);
            desk.last_escape = None;
            if matches!(why, Ended::Stopped | Ended::Escape) {
                // The person's own stop is the end of a yes that is being made too: no lease is made for it, whether one stood or not.
                desk.stop_the_making(None);
            }
            desk.end(why)
        };
        let Some(lease) = ended else { return false };
        self.tell_adapter("stop", &Asker::new(lease.thread, Caller::Person));
        (self.log)(&format!("attended: lease taken away ({what})"));
        true
    }

    /// An Escape: the second one soon enough after the first takes the lease away; the first is only remembered, and only while there is a lease.
    fn escape(&self) -> bool {
        let now = self.now();
        let double = {
            let mut desk = self.desk.locked();
            desk.expire(now);
            if desk.lease.is_none() {
                desk.last_escape = None;
                return false;
            }
            let double = desk.last_escape.is_some_and(|first| now >= first && now - first <= DOUBLE_ESC_MS);
            desk.last_escape = if double { None } else { Some(now) };
            double
        };
        double && self.take_away("double Escape", Ended::Escape)
    }

    /// Lets the held lease go on, as the person's own word: the same as `resume` of the Thread that holds it.
    fn go_on(&self) -> bool {
        let now = self.now();
        let held = {
            let mut desk = self.desk.locked();
            desk.expire(now);
            desk.lease.as_ref().filter(|lease| lease.pause.is_some()).map(|lease| (lease.thread.clone(), lease.id.clone()))
        };
        let Some((thread, lease)) = held else { return false };
        let request = Request { lease: Some(lease), ..Request::of(Op::Resume) };
        let reply = self.resume_by(&Asker::new(thread, Caller::Person), &request);
        reply.ok
    }
}
