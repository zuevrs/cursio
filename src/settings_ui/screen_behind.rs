//! What stands behind a "no" that macOS says to Screen Recording, for the two places of Settings that tell it: the page `macOS permissions` and the row under `Also the screen` of the Tools page.
//!
//! Both read the system's word to the program that is running (`screen::access`), which costs nothing. That word is "no" for a copy that was running when the person switched the screen on in System
//! Settings: macOS gives the leave to a copy that is opened after it was allowed, and asks the person to reopen the app. The list of the screen button of a Thread already tells that apart from a refusal, by
//! asking a new program of the same code (`screen::no_told`, the words "Reopen Cursio to use Screen Recording"), so a person who looked at Settings before and the list after was told two things at once.
//! Settings asks the same question and says the same words, and nothing else of it is its own: the answer is kept by `screen::leave`, forgotten where the window comes back to the front, and a new
//! program is asked only off the window's thread.
//!
//! Only the system's yes to this very program is a yes: a leave that waits for a reopen is never read as allowed here, and no answer of the new program takes a yes of this program away. The mouse and the
//! keyboard (Accessibility) are another answer, and what macOS says of them is read as it always was. An answer of a look that was begun before the window came back to the front is let go, as is the answer
//! that comes to a window that is put away.

use super::*;
use crate::screen::Access as ScreenAccess;
#[cfg(any(not(windows), test))]
use crate::screen::Leave;

/// What stands behind a "no" of macOS to Screen Recording, as far as a new program of the same code tells it (`screen::leave`). A PC asks no such program, so it has nothing but a plain refusal.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(all(windows, not(test)), allow(dead_code))]
pub(super) enum Behind {
    /// Not told yet (the look is made off the window's thread), or the system said yes and nothing is asked: the "no" stands as the system said it.
    #[default]
    Looking,
    /// The new program is not let either, or this is a copy that macOS may know by another entry than the one that Settings shows as on: the leave is not given to this copy, and the pane of System
    /// Settings is where it is mended.
    Refused,
    /// The new program is let: the leave was given after this copy began, and the one step is to reopen Cursio. It is no refusal, and no yes for this copy.
    Reopen,
    /// The new program could not be asked or did not answer: neither a yes nor a no. The next look asks once more.
    Unchecked,
}

impl Behind {
    /// What a leave that was told stands for. Only the new program's yes and the check that could not be made say more than a refusal; a yes of the system to this very program, or of nobody, never
    /// stands behind a no.
    #[cfg(any(not(windows), test))]
    pub(super) fn of(leave: &Leave) -> Behind {
        match leave {
            Leave::Restart => Behind::Reopen,
            Leave::Unknown => Behind::Unchecked,
            Leave::Refused | Leave::OtherCopy(_) | Leave::NoList(_) | Leave::Given | Leave::Unasked => Behind::Refused,
        }
    }

    /// Whether the new program is still to be asked: the system said no (`recording` is what it said) and nothing is told of why.
    pub(super) fn is_to_ask(self, recording: bool) -> bool {
        !recording && self == Behind::Looking
    }
}

/// The words under the row `Also the screen` for what macOS has allowed (`access`) and what stands behind its no to the screen (`behind`). Where the screen waits for a reopen, or the check could not be
/// made, the sentence about the screen is the one that the list of the screen button says, and the mouse and the keyboard keep their own sentence where they are what is missing. None where nothing is
/// missing and nothing is said.
pub(super) fn tools_said(access: ScreenAccess, behind: Behind) -> Option<String> {
    let told = match behind {
        Behind::Reopen if !access.recording => Some(tr!("Reopen Cursio to use Screen Recording")),
        Behind::Unchecked if !access.recording => Some(tr!("What macOS allows could not be checked")),
        _ => None,
    };
    match told {
        Some(first) => match (ScreenAccess { recording: true, ..access }).sentence() {
            Some(rest) => Some(format!("{first}. {rest}")),
            None => Some(first.to_string()),
        },
        None => access.sentence().map(str::to_string),
    }
}

/// What the button under the row `Also the screen` asks macOS for: what is missing, where a screen that is on and waits for a reopen is not (the pane has nothing to switch for it). Nothing is missing
/// when the button has nothing to ask, and the row stands with its sentence alone.
pub(super) fn to_allow(access: ScreenAccess, behind: Behind) -> ScreenAccess {
    ScreenAccess { recording: access.recording || behind == Behind::Reopen, ..access }
}

/// The look at what stands behind a "no", as one window runs it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Asking {
    /// Counted up where the window comes back to the front: what a new program said before the person's visit to System Settings is not trusted, so a look that began before it is let go when it is done.
    pub(super) generation: u64,
    /// A look is under way: no other is begun.
    pub(super) under_way: bool,
}

impl SettingsView {
    /// Asks the new program, off the window's thread, where the system said no to Screen Recording and nothing is told of why. One look at a time; the page is made again when it is told.
    pub(super) fn look_behind_the_no(&mut self, cx: &mut Context<Self>) {
        if self.screen_look.under_way {
            return;
        }
        self.screen_look.under_way = true;
        let generation = self.screen_look.generation;
        let ask = self.permissions_system.look_behind_the_no();
        cx.spawn(async move |this, cx| {
            let behind = cx.background_executor().spawn(async move { ask() }).await;
            // A window that is put away by now is not there to be told.
            let _ = this.update(cx, |this, cx| this.told_behind_the_no(generation, behind, cx));
        })
        .detach();
    }

    /// The look has told: both places say it, unless it began before the window came back to the front (what it found is of the time before, and the look that began after is the one to be told).
    pub(super) fn told_behind_the_no(&mut self, generation: u64, behind: Behind, cx: &mut Context<Self>) {
        if generation != self.screen_look.generation {
            return;
        }
        self.screen_look.under_way = false;
        if self.screen_behind != behind || self.permissions.behind != behind {
            self.screen_behind = behind;
            self.permissions.behind = behind;
            cx.notify();
        }
    }

    /// The window came back to the front, and the person may have been in System Settings, switching the screen on or off: what the new program said is not trusted, and a look that is under way is let
    /// go when it is done. The reads that follow ask anew.
    pub(super) fn forget_behind_the_no(&mut self) {
        self.screen_look.generation += 1;
        self.screen_look.under_way = false;
        self.permissions_system.forget_behind_the_no();
    }
}
