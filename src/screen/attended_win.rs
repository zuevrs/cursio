//! Windows actions that are bound to ONE verified target.
//!
//! An agent that is allowed to work in a window of the person's desktop works through this adapter and through nothing else: it names a window, and the adapter
//! looks at that window, tells what is in it, frames one element for the person, and, after the person has said yes to that, makes ONE call on that element through
//! UI Automation. It has no way to click at a place, press a key, move or raise a window, or read what is under the pointer: those are not in [`backend::Backend`], so
//! a backend that is wired later has nothing of the kind to implement, and a caller that asks for one has nobody to ask.
//!
//! # The boundary, version 1
//!
//! One function, [`handle`]: a JSON object in, a JSON object out. Every request has `v` (1) and `op`. The keys that the host puts in (`thread`, `lease`, `window`,
//! `scope`, `generation`, `frame`) are never taken from the agent: the host holds the lease and writes them, and the adapter compares them with what it made or was
//! told by the host. What the agent says is the `selector` and the `action`. There is no key for consent, an agent id, a role or a risk class, and a request that has
//! a key that its operation does not take is refused, not read as far as it goes.
//!
//! | op        | keys besides `v` and `op`                                                                   | what happens                                                          |
//! |-----------|---------------------------------------------------------------------------------------------|-----------------------------------------------------------------------|
//! | `preview` | `thread` `lease` `window` `scope`, optional `generation`                                    | looks at the window, tells its tree; the first look makes the lease   |
//! | `show`    | `thread` `lease` `window` `scope` `generation` `frame` `selector` `action`                  | frames the element for the person; nothing is done                    |
//! | `act`     | the same as `show`                                                                          | after the person's yes: one call on the element that was shown        |
//! | `pause`   | `lease` (none: all)                                                                         | the person has the work; what was shown is dropped                    |
//! | `resume`  | `thread` `lease` `window` `scope` `generation`                                              | looks again at the window, hands the work back with a new generation  |
//! | `stop`    | `lease` (none: all)                                                                         | the lease ends for good; what was shown is dropped                    |
//! | `replay`  | the same as `show`                                                                          | `act` for a lease that replays a recorded run on a fresh build        |
//!
//! The answer is `{"ok": bool, "reason": text}`, with `tree` when a window was looked at and `evidence` when there is anything to prove. A refusal has `ok: false`,
//! and `evidence.code`, the word to branch on; when the lease was paused or ended by it, `evidence.lease` says which.
//!
//! `pause` and `stop` cannot be refused: they are read loosely, they do not ask who is asking, and a malformed one that names no lease ends them all. The host sends
//! `pause` when the person takes the keyboard or the mouse, when the agent needs to ask something, or when the window loses the focus, and `stop` when the person
//! presses Esc twice. A request that finds the window no longer in front, hidden, covered or blocked pauses the lease by itself, and one that finds the window
//! or its program replaced ends the lease by itself. The adapter has no hook into the keyboard or the focus: it cannot tell the person's hand from its own approval click,
//! so that is the host's to say.
//!
//! A pause or a stop does not wait politely: it is counted before it waits for the adapter, so a `show` or an `act` that is under way when it comes is refused with
//! `halted` at its last look, one that begins while it waits is refused at once, and what was shown never outlives it.
//!
//! # What makes a target ONE target
//!
//! A window is the handle, the program that owns it, WHEN that program started, and the thread that made the window (see `identity`). Windows reuses handles and
//! program numbers, so any three of the four can be a different window; they are asked again before every look and every call. A display is looked at as a view: a lease
//! for a display can neither be moved onto a window nor do anything, and a lease for a window can not be widened to its display.
//!
//! Until a backend is wired the adapter has nothing behind it, and every request but a pause or a stop is refused with `unwired`. On a PC the backend is the system (`system`): it
//! answers the facts that a look at a window asks of Windows, and it neither reads what is inside a window nor does anything in one.
//!
//! # The host's door
//!
//! The host does not speak this boundary: it drives a `Platform`, and its relay puts the controller's requests into the dialect of the Mac's adapter (the tree is an outline, a
//! look is found by its frame, the words of a refusal are the relay's). [`door`] is the `Platform` for this adapter: it takes that dialect, holds the person's yes (thread, lease,
//! window, whether the lease may act, until when) and the generation that the host names, and answers from this boundary. It decides nothing that the adapter does not.
//!
//! What a person is given of it is [`platform`]: one window, chosen from a list of the windows that a look could be made of ([`offer`]), lent to be looked at and never worked. It is
//! not offered yet (`OFFERED`).

mod backend;
mod display;
mod door;
mod geometry;
mod identity;
mod lookup;
mod offer;
mod ops;
mod platform;
mod presence;
mod protect;
mod revoke;
#[cfg(all(windows, not(test)))]
mod system;
mod wire;

#[cfg(test)]
mod door_tests;
#[cfg(test)]
mod fake_tests;
#[cfg(test)]
mod geometry_tests;
#[cfg(test)]
mod identity_tests;
#[cfg(test)]
mod lookup_tests;
#[cfg(test)]
mod matrix_tests;
#[cfg(test)]
mod offer_tests;
#[cfg(test)]
mod presence_tests;
#[cfg(test)]
mod protect_tests;
#[cfg(test)]
mod revoke_tests;
#[cfg(test)]
mod scope_tests;

use backend::Backend;
use identity::Identity;
use revoke::{Binding, Halts, Pending};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, PoisonError};

/// What the host holds for the leases that it has made: one table, one place that decides.
struct Adapter<B: Backend> {
    backend: B,
    /// By the name of the lease.
    bindings: BTreeMap<String, Binding>,
    /// What was shown to the person and waits for their yes: at most one, in the whole adapter.
    shown: Option<Pending>,
    /// By thread: the windows that it has done something in.
    acted: BTreeMap<String, BTreeSet<Identity>>,
    /// Counts the trees and the leases that were made, so that what one names is never what another named.
    serial: u64,
    /// The pauses and stops that were asked for, counted before they wait for their turn.
    halts: &'static Halts,
}

impl<B: Backend> Adapter<B> {
    const fn new(backend: B, halts: &'static Halts) -> Self {
        Adapter { backend, bindings: BTreeMap::new(), shown: None, acted: BTreeMap::new(), serial: 0, halts }
    }
}

/// What stands behind the adapter until a real backend is wired: nothing, and every fact it gives is a refusal.
struct Unwired;

impl Backend for Unwired {
    fn wired(&self) -> bool {
        false
    }
}

/// Reads a request, and answers it. A `pause` or a `stop` is read first, and loosely, so that no request can be made that does not end the work and that the work
/// does not stop for.
fn dispatch<B: Backend>(adapter: &mut Adapter<B>, request: &Value) -> Value {
    if let Some(revoking) = wire::revoking(request) {
        return wire::answer(Ok(adapter.revoke(&revoking)));
    }
    wire::answer(wire::parse(request).and_then(|request| adapter.run(request)))
}

static HALTS: Halts = Halts::new();

/// On a PC the system stands behind the adapter (`system::System`): it answers the facts that a look needs, and it refuses to read inside a window or to do anything in one. Anywhere else,
/// and in every test, nothing does (`Unwired`), and the tests stand a stand-in of their own behind an adapter that they make.
#[cfg(all(windows, not(test)))]
static ADAPTER: Mutex<Adapter<system::System>> = Mutex::new(Adapter::new(system::System, &HALTS));

#[cfg(any(not(windows), test))]
static ADAPTER: Mutex<Adapter<Unwired>> = Mutex::new(Adapter::new(Unwired, &HALTS));

/// Whether a person is offered window control on a PC at all. It is not yet: the screen button is not joined to the station of window control (`workspace::attended_front::start`), and the
/// station is not made (`attended_host::station::start`), so nothing of what is built here can be reached from the program, and a PC behaves as it did before it was built.
///
/// What is built, and tested on stand-ins: the list of windows that a person may choose from (`offer`), the platform that lends one window to look at (`platform`), the end of a lease when
/// its window goes, and the system's side of the adapter (`system`). What is missing, and what the switch waits for, is each of these: a door at which the programs of the Thread's panes are
/// answered (the Mac has a private socket of a Unix for it, and a PC has none yet), a reader of the inside of a window (`system::System::tree` refuses to read), and a look at a real desktop,
/// which has not been had: nothing here has been run against one. It is a constant, as the switch of the browser's native window is (`SHOWN` in `browser::native::windows`), so that turning it on
/// is a change that a person reads and not a setting that a program may be given.
pub(crate) const OFFERED: bool = false;

pub(crate) use platform::shipped;
#[cfg(all(windows, not(test)))]
pub(crate) use platform::{Offer, offered};

/// The boundary: one request of version 1 in, one answer out. On a PC the system stands behind it for the facts of a look and refuses the rest (`ADAPTER`); anywhere else nothing does, and every
/// look and every action is refused with `unwired`; a pause or a stop is answered.
pub(crate) fn handle(request: &Value) -> Value {
    // A pause or a stop is counted before it waits for its turn. A request that is being done while it waits sees that it is there, and a request that starts while it
    // waits is refused, so that no look and no call that began after the person said stop is done before the stop is.
    if wire::revoking(request).is_some() {
        HALTS.ask();
    }
    let mut adapter = ADAPTER.lock().unwrap_or_else(PoisonError::into_inner);
    dispatch(&mut *adapter, request)
}
