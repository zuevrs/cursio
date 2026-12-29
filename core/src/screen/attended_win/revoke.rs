//! What a lease is allowed to do now, and what is waiting for the person's go-ahead.
//!
//! A lease is bound to ONE window, ONE thread and ONE scope when it is first used, and it can only get smaller from then on: it is active, or paused (the person has
//! the work, and it may be handed back), or ended (never again: a new lease is made). What was shown to the person and waits for their go-ahead is the pending
//! operation, and every way of pausing or ending its lease empties it: what was approved a minute ago, in a window that has since been taken over, is no approval.
//!
//! There is one pending operation in the whole adapter, not one per lease, because there is one frame on the screen: what the person sees framed is what they approve,
//! and a second `show` takes the frame, and with it the approval, from the first.

use super::backend::Monitor;
use super::display;
use super::identity::Identity;
use super::lookup::Frame;
use super::wire::{Action, Refusal, Scope, Target, Who};
use serde_json::json;
use std::sync::atomic::{AtomicU64, Ordering};

/// How long a shown action waits for its go-ahead, in milliseconds. A person who has walked away has not approved what they last saw.
pub(super) const PENDING_FOR_MS: u64 = 60_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum State {
    Active,
    /// Why it was paused: the code of the refusal that paused it, or `paused` for the host's own pause.
    Paused(&'static str),
    /// Why it ended: the code of the refusal that ended it, or `stopped` for the host's stop.
    Revoked(&'static str),
}

impl State {
    pub(super) fn word(self) -> &'static str {
        match self {
            State::Active => "active",
            State::Paused(_) => "paused",
            State::Revoked(_) => "revoked",
        }
    }
}

/// A lease works either live, as the person asks, or as a replay of what was recorded; it never does both.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mode {
    Live,
    Replay,
}

/// An action that was shown (the element was framed for the person) and has not been done.
#[derive(Clone, Debug)]
pub(super) struct Pending {
    pub lease: String,
    pub frame: String,
    pub runtime_id: Vec<i32>,
    pub rect: super::backend::Rect,
    pub automation_id: String,
    pub action: Action,
    pub shown_at: u64,
}

/// The pauses and stops that were asked for, and those that are done. The person's word does not queue behind work: it is counted the moment it is said, before it
/// waits for the adapter, and work that is under way looks at it again at its last moment.
pub(super) struct Halts {
    asked: AtomicU64,
    done: AtomicU64,
}

impl Halts {
    pub(super) const fn new() -> Self {
        Halts { asked: AtomicU64::new(0), done: AtomicU64::new(0) }
    }

    /// A pause or a stop is on its way.
    pub(super) fn ask(&self) {
        self.asked.fetch_add(1, Ordering::SeqCst);
    }

    /// A pause or a stop is on its way and is not done yet.
    pub(super) fn waiting(&self) -> bool {
        let done = self.done.load(Ordering::SeqCst);
        self.asked.load(Ordering::SeqCst) > done
    }

    /// Everything that was asked for until now.
    pub(super) fn upto(&self) -> u64 {
        self.asked.load(Ordering::SeqCst)
    }

    /// Everything that was asked for until `upto` is done.
    pub(super) fn did(&self, upto: u64) {
        self.done.fetch_max(upto, Ordering::SeqCst);
    }
}

/// An ended lease is refused with this, whatever it is asked.
pub(super) fn revoked(since: &'static str) -> Refusal {
    Refusal::new("revoked", "that lease has ended").with(json!({ "since": since }))
}

/// What a lease is bound to, as it was when the lease was first used. The scope is a part of it, not a claim that goes along with it: a lease of a display is a lease of a
/// display for as long as it lives, and it can never be turned into the lease of a window, which is the only one that input is ever done for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Place {
    /// One window, and the class that it had, so that a handle that is reused for a window of another class is known.
    Window { identity: Identity, class: String },
    /// One display, as it was: if its place, its size or its scale are not what they were, it is not the display that was approved.
    Display(Monitor),
}

impl Place {
    pub(super) fn scope(&self) -> Scope {
        match self {
            Place::Window { .. } => Scope::Window,
            Place::Display(_) => Scope::Display,
        }
    }
}

/// What a request names, read in the spelling of the scope that it says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Wanted {
    Window(Identity),
    Display(u32),
}

pub(super) fn wanted(target: &Target) -> Result<Wanted, Refusal> {
    match target.scope {
        Scope::Window => Identity::parse(&target.window).map(Wanted::Window),
        Scope::Display => display::parse(&target.window).map(Wanted::Display),
    }
}

#[derive(Clone, Debug)]
pub(super) struct Binding {
    pub thread: String,
    pub place: Place,
    pub state: State,
    pub generation: u64,
    pub frame: Option<Frame>,
    pub mode: Option<Mode>,
    /// The order in which leases were made, for forgetting the oldest of the ended ones.
    pub seq: u64,
}

impl Binding {
    pub(super) fn generation_word(&self) -> String {
        format!("g{}", self.generation)
    }

    /// Whether a request is of this lease: the same thread, the same scope, the same window or display. A lease is not lent to another thread, moved to another window,
    /// or widened to a display (or a display lease narrowed to a window). What the request names was read in the spelling of the scope that it says, so a name of the
    /// other scope than the lease's is a request for the other scope.
    pub(super) fn belongs(&self, who: &Who, wanted: &Wanted) -> Result<(), Refusal> {
        if self.thread != who.thread {
            return Err(Refusal::new("lease_other_thread", "that lease belongs to another thread"));
        }
        match (&self.place, wanted) {
            (Place::Window { identity, .. }, Wanted::Window(asked)) if identity == asked => Ok(()),
            (Place::Window { .. }, Wanted::Window(_)) => Err(Refusal::new("lease_other_window", "that lease was made for another window")),
            (Place::Display(monitor), Wanted::Display(asked)) if monitor.id == *asked => Ok(()),
            (Place::Display(_), Wanted::Display(_)) => Err(Refusal::new("lease_other_display", "that lease was made for another display")),
            (place, _) => Err(Refusal::new("scope_mismatch", format!("that lease was approved for the {} only", place.scope().word()))),
        }
    }


    /// Whether the lease may be used now.
    pub(super) fn usable(&self) -> Result<(), Refusal> {
        match self.state {
            State::Active => Ok(()),
            State::Paused(since) => Err(Refusal::new("paused", "the work is paused until the person hands it back").with(json!({ "since": since }))),
            State::Revoked(since) => Err(revoked(since)),
        }
    }

    pub(super) fn current(&self, generation: &str) -> Result<(), Refusal> {
        if self.generation_word() != generation {
            return Err(Refusal::new("stale_generation", "the lease has been handed back since that").with(json!({ "generation": self.generation_word() })));
        }
        Ok(())
    }

    /// Pauses or ends the lease: the tree that was told is no longer the one to pick from. An ended lease stays ended, and a pause does not replace the reason of an
    /// earlier one.
    pub(super) fn end(&mut self, state: State) {
        match (self.state, state) {
            (State::Revoked(_), _) | (State::Paused(_), State::Paused(_)) => {}
            _ => self.state = state,
        }
        self.frame = None;
    }
}
