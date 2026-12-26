//! A conversation that listens by itself, carried over the person's own "Switch to".
//!
//! A conversation stands still when Cursio is not in front (`call_focus`), and "Switch to" is the press that takes the person out of Cursio on purpose: the app of the shared window comes to the front so that
//! the agent can work it. A conversation that stood still for that press made the person resume it, and switch again, for every command. So a conversation that the person began, that listens by itself and is
//! going now (not paused, over, muted or deaf), is carried over that press and over no other: it stays where the person is with its microphone as it was, the strip over the app is lit to say that it listens, the
//! answer that comes is said once, and it listens after it as it always does. Nothing here begins a conversation, takes dictation, opens a device of its own or brings an app to the front.
//!
//! It is held to everything that it stands on, at every look (`call_focus`), and the first thing that stops holding ends it for good: the strip is up and lit for it (the person who turns the lit microphone
//! off ends it), the share is the same one, of the same app and window, the app has said that it has the keyboard (or has not been waited for longer than `FRONT_WAIT`), the Thread of the conversation is the
//! one in front of the window, and the conversation goes on by itself. A press that was turned away, an app that is not in front any more, a share that is over or another one, a strip that is gone, a Thread that
//! is left, a pause, a stop, a lost permission or microphone and the person coming back to Cursio each end it. The conversation is then where the person is: in Cursio it goes on as it does there, anywhere else it
//! stands still as it does when the window is left. It is never gone on with by itself, and a press of "Switch to" that comes while it stands still carries nothing: its next listening is the person's own
//! press of the strip's microphone (`call_handed_begins`).

mod handoff;
use handoff::Handoff;
use super::*;
use crate::screen::attended_host::bridge::{Desktop, Press};
use crate::screen::attended_ui as share;
use std::sync::Arc;

/// How long the app of the shared window may take to say that it has the keyboard after the person asked for it. The platform looks for half a second at the most, and the press waits its turn behind the jobs
/// that came before it; an app that has not said by then is not waited for any longer.
const FRONT_WAIT: Duration = Duration::from_secs(3);

/// A conversation that is carried over a press of "Switch to" (`Seat::carry`).
pub(super) struct Carry {
    /// The Thread whose share it is, by the name that the strip knows it by.
    thread: String,
    /// The window that was shared when it began, as the platform numbers it and the app that it is of. Its title is no part of who it is: it changes with what the window shows.
    window: (u32, String),
    /// The press that lights the strip for as long as the conversation is carried. It is the conversation's own, made here: the strip's microphone has no talk of its own to light it for.
    press: Arc<Press>,
    /// When it began, so that the app is given a moment to say that it has the keyboard.
    since: Instant,
    /// Cursio's window was seen out of front while it was carried: the person is in the other app, and their coming back to Cursio is the end of it.
    left: bool,
    transfer: Handoff,
}

impl Carry {
    /// The conversation is not carried any more: the strip goes dark.
    pub(super) fn dark(&self) {
        self.press.closed();
    }
}

/// What the strip says now of the share that a Thread holds.
struct Shown {
    /// The window that is shared, as the platform numbers it and the app that it is of: none where a whole screen is shared.
    window: Option<(u32, String)>,
    up: bool,
    lit: bool,
    /// The press of "Switch to" has not been answered yet.
    fronting: bool,
    handed: bool,
    /// The last press was turned away.
    turned: bool,
}

/// What the strip says of the share that `thread` holds, none where it holds none that goes on.
fn shown(thread: &str) -> Option<Shown> {
    share::with(|ui| {
        if !ui.is_of(thread) {
            return None;
        }
        let live = ui.live()?;
        let window = match &live.scope {
            share::Scope::Window { id, app, .. } => Some((*id, app.clone())),
            share::Scope::Display { .. } => None,
        };
        Some(Shown { window, up: ui.strip_up(), lit: live.listening, fronting: ui.fronting(), handed: live.handed, turned: live.turned.is_some() })
    })
}

impl Shell {
    /// Whether the conversation is carried over a press of "Switch to" now: the person is in the app that they asked for, and the conversation is where they are (`call_in_front`).
    pub(in crate::shell) fn call_is_carried(&self) -> bool {
        self.talk.seat.as_ref().is_some_and(|seat| seat.carry.is_some())
    }

    /// Looks after the carrying, at every look at where the person is (`call_focus`), and before that look is made: a press of "Switch to" since the last look carries a conversation that goes on by itself,
    /// and one that is carried is let go of at the first look where something that it stands on does not hold. The window leaves the front while the app is being brought, so this is asked in that moment
    /// too, and not only at the next beat; the press is in the strip before the app is asked for.
    pub(super) fn call_carry_follows(&mut self, window: &Window, cx: &App) {
        let fronts = share::with(|ui| ui.fronts());
        let pressed = match self.talk.seat.as_mut() {
            Some(seat) => {
                let pressed = fronts > seat.fronts;
                seat.fronts = fronts;
                pressed
            }
            None => return,
        };
        if !self.call_is_carried() {
            if pressed {
                self.call_carry_begins(window, cx);
            }
            return;
        }
        if !pressed && let Some(transfer) = self.call_carry_stands(window, cx) {
            let away = !crate::notify::window_active(window);
            if let Some(carry) = self.talk.seat.as_mut().and_then(|seat| seat.carry.as_mut()) {
                carry.left |= away;
                carry.transfer = transfer;
            }
        } else {
            self.call_carry_ends();
        }
    }

    /// The conversation is not carried any more, if it was: the strip goes dark, and the next look at where the person is (`call_focus`) finds the conversation where they are.
    pub(in crate::shell) fn call_carry_ends(&mut self) {
        if let Some(carry) = self.talk.seat.as_mut().and_then(|seat| seat.carry.take()) {
            carry.dark();
        }
    }

    /// The person pressed "Switch to" since the last look: the conversation is carried if it was where they were until this moment, listens by itself and is going, and the share is the Thread's own, of a
    /// window, with the strip up and the app asked for (or already in front, where the answer came first). The strip is lit for it, which is what says to the person that it listens from there.
    fn call_carry_begins(&mut self, window: &Window, cx: &App) {
        let now = self.call_clock();
        // A press of the strip's microphone already carries the conversation, and one carry is enough.
        if self.strip_talk.is_some() {
            return;
        }
        let Some(thread) = self.call_thread_in_front(cx) else { return };
        let Some(seat) = self.talk.seat.as_ref() else { return };
        if seat.intro.is_some() || seat.focus != Some(true) || !self.call_goes_on_by_itself(now, &thread) {
            return;
        }
        let Some(Shown { window: Some(of), up: true, turned: false, fronting, handed, .. }) = shown(&thread) else { return };
        if !(fronting || handed) {
            return;
        }
        let press = Press::new(&thread, Arc::new(Desktop));
        if !press.opened() {
            return;
        }
        let left = !crate::notify::window_active(window);
        if let Some(seat) = self.talk.seat.as_mut() {
            let transfer = if handed { Handoff::Confirmed } else { Handoff::Pending };
            seat.carry = Some(Carry { thread, window: of, press, since: now, left, transfer });
        }
    }

    /// Whether everything that the carrying stands on holds now.
    fn call_carry_stands(&self, window: &Window, cx: &App) -> Option<Handoff> {
        let carry = self.talk.seat.as_ref()?.carry.as_ref()?;
        let now = self.call_clock();
        // The person who is back in Cursio is where the conversation is with no hand-over at all: it is theirs there as it always is, and the strip is not lit for it.
        if carry.left && crate::notify::window_active(window) {
            return None;
        }
        if self.call_thread_in_front(cx).as_deref() != Some(carry.thread.as_str()) || !self.call_goes_on_by_itself(now, &carry.thread) {
            return None;
        }
        let strip = shown(&carry.thread)?;
        let on_its_way = strip.fronting && now.saturating_duration_since(carry.since) <= FRONT_WAIT;
        if !strip.up || !strip.lit || strip.turned || strip.window.as_ref() != Some(&carry.window) {
            return None;
        }
        carry.transfer.observe(strip.handed, on_its_way)
    }

    /// Whether the conversation listens by itself and is going: hands-free, with nothing that stands it still, ends it or shuts its microphone (a pause of any kind, the person's mute, a lost permission or
    /// microphone, the person's stop of the voice, an end).
    fn call_goes_on_by_itself(&self, now: Instant, _thread: &str) -> bool {
        #[cfg(target_os = "macos")]
        if let Some(direct) = self.talk.direct.as_ref() {
            return direct.controlling() && self.talk.seat.as_ref().is_some_and(|seat|
                share::with(|ui| ui.call_of(_thread) == Some(seat.number) && ui.live().is_some_and(|live|
                    live.reach == share::Reach::Work && live.paused.is_none() && !live.scope.is_display())));
        }
        let Some(snapshot) = self.talk.turns.as_ref().and_then(|turns| turns.snapshot(now)) else { return false };
        snapshot.mode == Mode::HandsFree && snapshot.armed && !snapshot.muted && !matches!(snapshot.phase, Phase::Paused(_) | Phase::Ended(_))
    }

    /// The Thread of the conversation, by the name that the strip knows it by, where it is the one in front of the window: its pane is shown, and the keyboard of the window is in it.
    pub(super) fn call_thread_in_front(&self, cx: &App) -> Option<String> {
        if !self.call_seat_in_front(cx) {
            return None;
        }
        let seat = self.talk.seat.as_ref()?;
        let chat = seat.workspace.read(cx).voice_chat_to_stop(seat.pane)?;
        let own = crate::screen::attended::thread_name(chat.entity_id().as_u64());
        let focused = self.workspace()?.read(cx).focused_thread_name()?;
        (own == focused).then_some(own)
    }
}
