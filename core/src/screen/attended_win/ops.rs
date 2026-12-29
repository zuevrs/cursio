//! What each request does, and the order in which it looks before it does it.
//!
//! The order is the same for everything that touches a window: the lease is the one that was made for this thread, this window and this scope; it is active; the
//! request names the generation and the tree that the lease is at; the window is still the one that was approved (handle, program and its start, class); it is not a
//! window that is never driven; the screen is the person's and the window is shown; for `show` and `act` it is also the window in front, and the place of the element
//! is not under another window; the tree is read anew, and the element is found again in it. Only then is a frame shown, or one call made.
//!
//! What goes wrong is of three kinds, and the kind says what happens to the lease. The window or its program is no longer the one that was approved, or it is a kind of
//! window that is never driven: the lease ends. The window is not where the person is (hidden, behind another, a dialog open, the screen locked, moved off every
//! monitor): the lease is paused, and what was shown is dropped, because an approval is only good for the screen that the person saw. The request itself was wrong or
//! the element is not as it was said: only that request is refused.

use super::Adapter;
use super::backend::{Backend, DoError, Monitor, Rect, Snapshot, TreeError};
use super::display;
use super::geometry::{self, Geometry, Seen};
use super::identity::{self, Identity, Live};
use super::lookup::{self, Found, Frame, said};
use super::presence;
use super::protect;
use super::revoke::{Binding, Mode, PENDING_FOR_MS, Pending, Place, State, Wanted, revoked, wanted};
use super::wire::{Action, Done, Ending, Refusal, Request, Revoking, Scope, Target, Who, Work};
use crate::screen::tree::{MOST_TREE_DEPTH, MOST_TREE_ELEMENTS};
use serde_json::{Value, json};

/// The most leases that are active or paused at once.
pub(super) const MOST_LEASES: usize = 8;

/// The most ended leases that are kept, so that an ended lease is still told from one that never was.
pub(super) const MOST_ENDED: usize = 64;

/// The most windows that are remembered as worked in, for each thread, and the most threads.
pub(super) const MOST_ACTED: usize = 256;
pub(super) const MOST_THREADS: usize = 256;

/// What went wrong, and so what happens to the lease.
pub(super) enum Trouble {
    /// The window or its program is not the one that was approved, or is not one to drive: the lease ends.
    End(Refusal),
    /// The window is not where the person is: the lease is paused.
    Hold(Refusal),
    /// Only this request is refused.
    Plain(Refusal),
}

/// What a request that names a lease has to have right before anything is looked at.
#[derive(Clone)]
struct Known {
    identity: Identity,
    class: String,
    frame: Frame,
    mode: Option<Mode>,
}

fn window_timeout() -> Refusal {
    Refusal::new("window_timeout", "Wait for the window to respond and check what changed before resuming")
}

fn password() -> Refusal {
    Refusal::new("password", "Finish the protected entry yourself and resume in a different field")
}

fn view_only() -> Refusal {
    Refusal::new("view_only", "a display is only looked at: nothing is shown on it or done in it")
}

fn no_lease() -> Refusal {
    Refusal::new("no_lease", "there is no such lease: the window is looked at first")
}

/// What is said when no backend stands behind the adapter, and by the list of windows that a person may choose from when it has none to ask.
pub(super) const UNWIRED: &str = "this build has no Windows backend wired in, so nothing can be looked at or done";

/// Every fact that has to hold of a window before anything is told of it or done in it, asked of `backend`. The adapter asks it before each look, show and act (`Adapter::vouch`), and the
/// list of the windows that a person may choose from asks it of each window before the window is offered, so that a window that a look would end or pause is not one that is offered.
pub(super) fn vouched(backend: &impl Backend, identity: &Identity, class: Option<&str>, front: bool) -> Result<(Live, Geometry), Trouble> {
    let live = identity::verify(backend, identity, class).map_err(Trouble::End)?;
    protect::classify(backend, &live).map_err(Trouble::End)?;
    presence::shown(backend, &live.window).map_err(Trouble::Hold)?;
    if front {
        presence::in_front(backend, identity, &live.window).map_err(Trouble::Hold)?;
    }
    geometry::counted(backend).map_err(Trouble::Hold)?;
    let geometry = Geometry::of(&live.window, backend.monitors()).map_err(Trouble::Hold)?;
    Ok((live, geometry))
}

impl<B: Backend> Adapter<B> {
    /// Does what a request asks, or says why not. Nothing is looked at or done unless a backend stands behind this adapter.
    pub(super) fn run(&mut self, request: Request) -> Result<Done, Refusal> {
        if !self.backend.wired() {
            return Err(Refusal::new("unwired", UNWIRED));
        }
        // What was shown and waited too long is taken off the screen by the next request of any kind, but a call for it finds out for itself that it was too late.
        if !matches!(request, Request::Act(_) | Request::Replay(_)) {
            self.sweep();
        }
        match request {
            Request::Preview { who, target, generation } => self.preview(&who, &target, generation.as_deref()),
            Request::Resume { who, target, generation } => self.resume(&who, &target, &generation),
            Request::Show(work) => self.show(&work),
            Request::Act(work) => self.act(&work, Mode::Live),
            Request::Replay(work) => self.act(&work, Mode::Replay),
        }
    }

    /// Every fact that has to hold of a window before anything is told of it or done in it.
    fn vouch(&self, identity: &Identity, class: Option<&str>, front: bool) -> Result<(Live, Geometry), Trouble> {
        vouched(&self.backend, identity, class, front)
    }

    /// The tree of the window, read anew.
    fn read(&mut self, identity: &Identity) -> Result<Snapshot, Trouble> {
        self.backend.owned_tree(identity.hwnd, identity.pid, identity.thread, MOST_TREE_DEPTH, MOST_TREE_ELEMENTS).map_err(|error| match error {
            TreeError::Timeout => Trouble::Hold(window_timeout()),
            TreeError::Password => Trouble::Hold(password()),
            TreeError::Gone => Trouble::End(Refusal::new("window_gone", "that window is gone")),
            TreeError::Denied => Trouble::End(Refusal::new("inaccessible", "Windows does not let Cursio look inside that window")),
            TreeError::Failed(why) => Trouble::Plain(Refusal::new("tree_failed", format!("the window could not be read: {}", said(&why)))),
        })
    }

    /// Lets what went wrong act on the lease it went wrong for, and gives the refusal to answer with.
    fn settle(&mut self, lease: &str, trouble: Trouble) -> Refusal {
        let (refusal, state) = match trouble {
            Trouble::End(refusal) => {
                let state = State::Revoked(refusal.code);
                (refusal, Some(state))
            }
            Trouble::Hold(refusal) => {
                let state = State::Paused(refusal.code);
                (refusal, Some(state))
            }
            Trouble::Plain(refusal) => (refusal, None),
        };
        let Some(state) = state else { return refusal };
        let Some(binding) = self.bindings.get_mut(lease) else { return refusal };
        binding.end(state);
        let word = binding.state.word();
        self.take_shown(Some(lease));
        refusal.with(json!({ "lease": word }))
    }

    fn failed<T>(&mut self, lease: &str, result: Result<T, Trouble>) -> Result<T, Refusal> {
        result.map_err(|trouble| self.settle(lease, trouble))
    }

    /// Takes what was shown, and its frame off the screen: that of one lease, or any. None if there was nothing.
    fn take_shown(&mut self, lease: Option<&str>) -> Option<Pending> {
        let ours = self.shown.as_ref().is_some_and(|shown| lease.is_none_or(|lease| shown.lease == lease));
        if !ours {
            return None;
        }
        self.backend.highlight(None);
        self.shown.take()
    }

    /// What was shown and has waited longer than a person can be held to a yes is no longer on the screen.
    fn sweep(&mut self) {
        let late = self.shown.as_ref().is_some_and(|shown| self.backend.now().saturating_sub(shown.shown_at) > PENDING_FOR_MS);
        if late {
            self.take_shown(None);
        }
    }

    /// A pause or a stop that was asked for and has not been done yet: whatever is under way is not gone on with. The pause or the stop itself is done in its turn, on
    /// the lease that it names.
    fn unhalted(&self) -> Result<(), Refusal> {
        if self.halts.waiting() {
            return Err(Refusal::new("halted", "the person has paused or stopped the work: nothing is looked at for an action until that is done"));
        }
        Ok(())
    }

    /// Makes room for one more lease, or says there is none.
    fn room(&mut self) -> Result<(), Refusal> {
        let ended = |binding: &Binding| matches!(binding.state, State::Revoked(_));
        if self.bindings.values().filter(|binding| !ended(binding)).count() >= MOST_LEASES {
            return Err(Refusal::new("too_many_leases", "too many leases are open: one has to end first"));
        }
        let mut old: Vec<(u64, String)> = self.bindings.iter().filter(|(_, binding)| ended(binding)).map(|(lease, binding)| (binding.seq, lease.clone())).collect();
        if old.len() >= MOST_ENDED {
            old.sort();
            for (_, lease) in old.iter().take(old.len() + 1 - MOST_ENDED) {
                self.bindings.remove(lease);
            }
        }
        Ok(())
    }

    /// The lease of a request that looks at a window or a display, if there is one: it has to be the one that was made for this thread, this scope and this window or
    /// display, and be usable. Gives what it was bound to when it was approved. A lease that does not exist yet is made after the target has been looked at, not before.
    fn admit(&mut self, who: &Who, wanted: &Wanted, generation: Option<&str>) -> Result<Option<Place>, Refusal> {
        if let Some(binding) = self.bindings.get(&who.lease) {
            binding.belongs(who, wanted)?;
            binding.usable()?;
            if let Some(generation) = generation {
                binding.current(generation)?;
            }
            return Ok(Some(binding.place.clone()));
        }
        if generation.is_some() {
            return Err(Refusal::new("stale_generation", "that lease has no generation yet"));
        }
        self.room()?;
        Ok(None)
    }

    /// Looks at a window and tells what is in it, or at a display and tells what windows are on it. The first look makes the lease.
    pub(super) fn preview(&mut self, who: &Who, target: &Target, generation: Option<&str>) -> Result<Done, Refusal> {
        match wanted(target)? {
            Wanted::Window(identity) => self.look_at_window(who, &identity, generation),
            Wanted::Display(id) => self.look_at_display(who, id, generation),
        }
    }

    /// Every fact that has to hold of a display before it is told of: it is the display that was approved, the screen is the person's, and its scale is known.
    fn vouch_display(&self, id: u32, approved: Option<&Monitor>) -> Result<Monitor, Trouble> {
        let layout = self.backend.monitors();
        if layout.iter().any(|monitor| monitor.id == id && !geometry::believed_dpi(monitor.dpi)) {
            return Err(Trouble::Hold(Refusal::new("dpi_unknown", "Windows did not say how large the pixels of that display are")));
        }
        if !geometry::sane(&layout) {
            return Err(Trouble::Hold(Refusal::new("screen_layout", "Windows described the monitors in a way that cannot be, so no place on the screen is believed")));
        }
        let Some(monitor) = layout.into_iter().find(|monitor| monitor.id == id) else {
            return Err(Trouble::End(Refusal::new("display_gone", "that display is not there any more")));
        };
        if approved.is_some_and(|approved| *approved != monitor) {
            return Err(Trouble::End(Refusal::new("display_changed", "that display is not as it was when it was approved")));
        }
        presence::calm(&self.backend).map_err(Trouble::Hold)?;
        geometry::counted(&self.backend).map_err(Trouble::Hold)?;
        Ok(monitor)
    }

    /// Looks at a display: which windows are on it. Nothing is read inside any of them, and there is nothing in it to show or to do.
    fn look_at_display(&mut self, who: &Who, id: u32, generation: Option<&str>) -> Result<Done, Refusal> {
        let kept = self.admit(who, &Wanted::Display(id), generation)?;
        let approved = match &kept {
            Some(Place::Display(monitor)) => Some(monitor),
            _ => None,
        };
        let vouched = self.vouch_display(id, approved);
        let monitor = self.failed(&who.lease, vouched)?;
        let tree = display::list(&self.backend, &monitor);
        self.serial += 1;
        let generation = match self.bindings.get_mut(&who.lease) {
            Some(binding) => binding.generation_word(),
            None => {
                let binding = Binding {
                    thread: who.thread.clone(),
                    place: Place::Display(monitor),
                    state: State::Active,
                    generation: 1,
                    frame: None,
                    mode: None,
                    seq: self.serial,
                };
                let word = binding.generation_word();
                self.bindings.insert(who.lease.clone(), binding);
                word
            }
        };
        Ok(Done::new("display read").tree(tree).evidence(json!({
            "display": display::token(id),
            "scope": "display",
            "generation": generation,
        })))
    }

    fn look_at_window(&mut self, who: &Who, identity: &Identity, generation: Option<&str>) -> Result<Done, Refusal> {
        let kept = self.admit(who, &Wanted::Window(identity.clone()), generation)?;
        let class = match &kept {
            Some(Place::Window { class, .. }) => Some(class.as_str()),
            _ => None,
        };
        // A failed refresh must not leave the previous approval available for retry.
        self.take_shown(Some(&who.lease));
        if let Some(binding) = self.bindings.get_mut(&who.lease) {
            binding.frame = None;
        }
        let vouched = self.vouch(identity, class, false);
        let (live, geometry) = self.failed(&who.lease, vouched)?;
        let read = self.read(identity);
        let snapshot = self.failed(&who.lease, read)?;
        // Provider calls can pump messages. Never publish a tree for a replaced owner or a former layout.
        let again = self.vouch(identity, Some(&live.window.class), false);
        let (after_read, after) = self.failed(&who.lease, again)?;
        self.unhalted()?;
        if after != geometry || live.window.title != after_read.window.title {
            return Err(Refusal::new("stale_frame", "the window changed during the look"));
        }
        let (tree, listed) = lookup::list(&live, &geometry, &snapshot, identity);
        self.serial += 1;
        let frame = Frame { title: live.window.title.clone(), token: format!("f{}", self.serial), listed, geometry };
        let token = frame.token.clone();
        let generation = match self.bindings.get_mut(&who.lease) {
            Some(binding) => {
                binding.frame = Some(frame);
                binding.generation_word()
            }
            None => {
                let binding = Binding {
                    thread: who.thread.clone(),
                    place: Place::Window { identity: identity.clone(), class: live.window.class.clone() },
                    state: State::Active,
                    generation: 1,
                    frame: Some(frame),
                    mode: None,
                    seq: self.serial,
                };
                let word = binding.generation_word();
                self.bindings.insert(who.lease.clone(), binding);
                word
            }
        };
        Ok(Done::new("tree read").tree(tree).evidence(json!({
            "window": identity.token(),
            "scope": "window",
            "generation": generation,
            "frame": token,
        })))
    }

    /// What a request for `show` or `act` has to have right: it is for the lease's window, the lease is active, and it is about the tree that was last told.
    fn known(&self, work: &Work) -> Result<Known, Refusal> {
        if work.target.scope == Scope::Display {
            return Err(view_only());
        }
        let wanted = wanted(&work.target)?;
        let Wanted::Window(identity) = &wanted else { return Err(view_only()) };
        let Some(binding) = self.bindings.get(&work.who.lease) else { return Err(no_lease()) };
        binding.belongs(&work.who, &wanted)?;
        binding.usable()?;
        binding.current(&work.generation)?;
        let Place::Window { class, .. } = &binding.place else { return Err(view_only()) };
        let Some(frame) = binding.frame.as_ref().filter(|frame| frame.token == work.frame) else {
            return Err(Refusal::new("stale_frame", "that is not the tree that was last told: look at the window again"));
        };
        Ok(Known { identity: identity.clone(), class: class.clone(), frame: frame.clone(), mode: binding.mode })
    }

    /// The window is still the one that was approved, it is where the person is, and the screen is as it was when the tree was told. With the pieces of an element that are
    /// seen, nothing lies over any of them.
    fn confirm(&mut self, known: &Known, lease: &str, parts: Option<&[Rect]>) -> Result<Live, Refusal> {
        let vouched = self.vouch(&known.identity, Some(&known.class), true);
        let (live, geometry) = self.failed(lease, vouched)?;
        if geometry != known.frame.geometry || live.window.title != known.frame.title {
            if let Some(binding) = self.bindings.get_mut(lease) {
                binding.frame = None;
            }
            self.take_shown(Some(lease));
            return Err(Refusal::new("stale_frame", "the window or screen changed: look again"));
        }
        if let Some(parts) = parts {
            let under = presence::uncovered(&self.backend, &known.identity, parts).map_err(Trouble::Hold);
            self.failed(lease, under)?;
        }
        Ok(live)
    }

    /// Everything that has to be so of the window and the element, now. Gives the window, the element, and what a person sees of it (in pixels).
    fn sight(&mut self, known: &Known, work: &Work) -> Result<(Live, Found, Seen), Refusal> {
        let lease = work.who.lease.as_str();
        let live = self.confirm(known, lease, None)?;
        let read = self.read(&known.identity);
        let snapshot = self.failed(lease, read)?;
        let (found, entry) = lookup::resolve(&work.selector, &known.frame, &snapshot, &known.identity)?;
        lookup::ready(&snapshot, &known.identity, &found, &work.action)?;
        let Some(seen) = known.frame.geometry.visible(found.rect) else {
            return Err(Refusal::new("offscreen_element", "most of that element is out of sight: outside its window, or off every monitor"));
        };
        if entry.rect != Some(found.rect) {
            return Err(Refusal::new("element_changed", "the element moved since the last look"));
        }
        // A provider can add a pattern without moving or renaming the control.
        if !entry.actions.contains(&work.action.word()) {
            return Err(Refusal::new("element_changed", "look again before using this action"));
        }
        if !lookup::current(&known.frame, &snapshot, &known.identity, &found) {
            return Err(Refusal::new("element_changed", "look again before using this element"));
        }
        // The last look is after the tree was read, so that what changed while it was being read is seen, and it is as close to the call as it can be.
        self.confirm(known, lease, Some(&seen.parts))?;
        Ok((live, found, seen))
    }

    /// Frames the element for the person. Nothing is done: what is shown waits for the go-ahead.
    pub(super) fn show(&mut self, work: &Work) -> Result<Done, Refusal> {
        self.unhalted()?;
        let known = self.known(work)?;
        let (live, found, seen) = self.sight(&known, work)?;
        // Nothing is framed for a person who has said stop while the tree was read.
        self.unhalted()?;
        // One frame is on the screen, and so one thing is shown: a second one takes the first one's place.
        self.take_shown(None);
        self.backend.highlight(Some(seen.frame));
        let shown_at = self.backend.now();
        self.shown = Some(Pending {
            lease: work.who.lease.clone(),
            frame: work.frame.clone(),
            runtime_id: found.runtime_id.clone(),
            rect: found.rect,
            automation_id: found.id.clone(),
            action: work.action.clone(),
            shown_at,
        });
        Ok(Done::new("shown, waiting for the person").evidence(json!({
            "window": known.identity.token(), "generation": work.generation, "frame": known.frame.token,
            "element": reviewed(&found, &known.frame.geometry, work),
            "action": describe(&work.action),
            "app": said(&live.process.image),
            "title": said(&live.window.title),
            "monitor": known.frame.geometry.monitor().map(|monitor| monitor.id),
            "wait_ms": PENDING_FOR_MS,
        })))
    }

    /// Does what was shown, once, to the element that was shown.
    pub(super) fn act(&mut self, work: &Work, mode: Mode) -> Result<Done, Refusal> {
        self.unhalted()?;
        let known = self.known(work)?;
        let lease = work.who.lease.as_str();
        if mode == Mode::Replay && matches!(work.action, Action::Scroll(_) | Action::Key(_)) {
            return Err(Refusal::new("denied", "review the scroll in a live window"));
        }
        if known.mode.is_some_and(|current| current != mode) {
            return Err(Refusal::new("mode_mismatch", "that lease works live, or replays, and not both"));
        }
        if mode == Mode::Replay && self.acted.get(&work.who.thread).is_some_and(|seen| seen.contains(&known.identity)) {
            return Err(Refusal::new("replay_same_window", "a replay is for a window of a fresh build, and that is a window that this thread already worked in"));
        }
        // An approval is used once, for what was shown: from here on it is spent, whatever comes of the request.
        let Some(shown) = self.take_shown(Some(lease)) else {
            return Err(Refusal::new("not_shown", "nothing was shown for that: what is shown is what the person approves"));
        };
        if shown.frame != work.frame || shown.action != work.action {
            return Err(Refusal::new("not_shown", "that is not what was shown"));
        }
        if self.backend.now().saturating_sub(shown.shown_at) > PENDING_FOR_MS {
            return Err(Refusal::new("expired", "what was shown waited too long for the go-ahead: it is shown again"));
        }
        let (_, found, seen) = self.sight(&known, work)?;
        self.unhalted()?;
        if self.backend.now().saturating_sub(shown.shown_at) > PENDING_FOR_MS {
            return Err(Refusal::new("expired", "the approval expired while reading the window"));
        }
        if found.runtime_id != shown.runtime_id || found.rect != shown.rect || found.id != shown.automation_id {
            return Err(Refusal::new("not_shown", "that is not the element that was shown"));
        }
        // The provider may block again while resolving the pattern.
        let halts = self.halts;
        let until = self.until;
        let (expected, target) = (known.clone(), found.clone());
        let approved = move |backend: &B, snapshot: &Snapshot| {
            let (known, found) = (expected, target);
            let Ok((live, geometry)) = vouched(backend, &known.identity, Some(&known.class), true) else { return false };
            let current = live.window.title == known.frame.title && geometry == known.frame.geometry
                && lookup::current(&known.frame, snapshot, &known.identity, &found)
                && geometry.visible(found.rect).is_some_and(|seen| presence::uncovered(backend, &known.identity, &seen.parts).is_ok());
            let now = backend.now();
            let start = super::backend::approval_start(shown.shown_at, now, until);
            current && super::backend::within_approval(start, now, PENDING_FOR_MS, until, halts.waiting())
        };
        let done = self.backend.checked(known.identity.hwnd, &found, &work.action.to_do(), until, approved);
        if done == Err(DoError::Changed) {
            self.unhalted()?;
            let now = self.backend.now();
            let start = super::backend::approval_start(shown.shown_at, now, until);
            if !super::backend::within_approval(start, now, PENDING_FOR_MS, until, false) {
                return Err(Refusal::new("expired", "the approval expired before the call"));
            }
            self.confirm(&known, lease, None)?;
        }
        // A failed COM call may already have changed the window. Spend the observation
        // and bind the mode even when the provider could not confirm the outcome.
        if done.is_ok() || matches!(done, Err(DoError::Failed(_) | DoError::Timeout)) {
            if let Some(binding) = self.bindings.get_mut(lease) {
                binding.mode = Some(mode);
                binding.frame = None;
            }
            if mode == Mode::Live {
                self.remember(&work.who.thread, &known.identity);
            }
            self.unhalted()?;
        }
        if done.is_ok() || matches!(done, Err(DoError::Failed(_))) {
            // A provider can return into a different foreground or a reused
            // HWND. Compare with the original lease before reporting success.
            let live = self.vouch(&known.identity, Some(&known.class), true);
            self.failed(lease, live)?;
            self.unhalted()?;
            if self.backend.now() >= until {
                return Err(Refusal::new("perform_failed", "the call may have taken effect after consent expired"));
            }
        }
        match done {
            Ok(()) => {}
            Err(DoError::Timeout) => return Err(self.settle(lease, Trouble::Hold(window_timeout()))),
            Err(DoError::Password) => return Err(self.settle(lease, Trouble::Hold(password()))),
            Err(DoError::Gone) => return Err(self.settle(lease, Trouble::End(Refusal::new("window_gone", "that window went away before the call")))),
            Err(DoError::Changed) => return Err(Refusal::new("element_changed", "that element is no longer what it was")),
            Err(DoError::Denied) => return Err(Refusal::new("denied", "that program did not let the call through")),
            Err(DoError::Failed(_)) => return Err(Refusal::new("perform_failed", "the action may have taken effect. Check the window before continuing")),
        }
        if matches!(work.action, Action::Scroll(_)) {
            self.confirm(&known, lease, Some(&seen.parts))?;
            self.unhalted()?;
            if self.backend.now() >= until {
                return Err(Refusal::new("perform_failed", "look again to confirm the scroll"));
            }
        }
        Ok(Done::new("done").evidence(json!({
            "window": known.identity.token(), "generation": work.generation, "frame": known.frame.token,
            "element": reviewed(&found, &known.frame.geometry, work),
            "action": describe(&work.action),
            "mode": if mode == Mode::Live { "live" } else { "replay" },
            "next": "preview",
        })))
    }

    fn remember(&mut self, thread: &str, identity: &Identity) {
        if self.acted.len() >= MOST_THREADS && !self.acted.contains_key(thread) {
            self.acted.pop_first();
        }
        let seen = self.acted.entry(thread.to_string()).or_default();
        if seen.len() >= MOST_ACTED {
            seen.pop_first();
        }
        seen.insert(identity.clone());
    }

    /// Hands a paused lease back, if the window is still what it was: everything is looked at again, and the lease goes on with a new generation and no tree.
    pub(super) fn resume(&mut self, who: &Who, target: &Target, generation: &str) -> Result<Done, Refusal> {
        let wanted = wanted(target)?;
        let Some(binding) = self.bindings.get(&who.lease) else { return Err(no_lease()) };
        binding.belongs(who, &wanted)?;
        match binding.state {
            State::Revoked(since) => return Err(revoked(since)),
            State::Active => return Err(Refusal::new("not_paused", "that lease is not paused")),
            State::Paused(_) => {}
        }
        binding.current(generation)?;
        // What is looked at again is what the lease was approved for, with what it was approved at: the window and its class, or the display as it was.
        let vouched = match binding.place.clone() {
            Place::Window { identity, class } => self.vouch(&identity, Some(&class), true).map(|_| ()),
            Place::Display(monitor) => self.vouch_display(monitor.id, Some(&monitor)).map(|_| ()),
        };
        self.failed(&who.lease, vouched)?;
        let Some(binding) = self.bindings.get_mut(&who.lease) else { return Err(no_lease()) };
        binding.generation += 1;
        binding.state = State::Active;
        binding.frame = None;
        Ok(Done::new("resumed").evidence(json!({ "generation": binding.generation_word(), "next": "preview" })))
    }

    /// Pauses or ends one lease, or all: what was shown is dropped, and so is the frame. This cannot fail, and it is not asked who is asking.
    pub(super) fn revoke(&mut self, request: &Revoking) -> Done {
        // Everything that was asked until now is done by the end of this, and what is asked after it is still waiting.
        let upto = self.halts.upto();
        let state = match request.ending {
            Ending::Pause => State::Paused("paused"),
            Ending::Stop => State::Revoked("stopped"),
        };
        let mut changed = 0;
        for (lease, binding) in &mut self.bindings {
            if request.lease.as_ref().is_some_and(|only| only != lease) {
                continue;
            }
            let before = binding.state;
            binding.end(state);
            if binding.state != before {
                changed += 1;
            }
        }
        let dropped = self.take_shown(request.lease.as_deref()).is_some();
        if request.lease.is_none() {
            // Whatever the frame was for, nothing on the screen stays framed after a stop of everything.
            self.backend.highlight(None);
        }
        self.halts.did(upto);
        let word = if request.ending == Ending::Stop { "stopped" } else { "paused" };
        Done::new(word).evidence(json!({ "leases": changed, "dropped": dropped }))
    }
}

fn reviewed(found: &Found, geometry: &Geometry, work: &Work) -> Value {
    let mut element = lookup::evidence_of(found, geometry);
    if matches!(work.action, Action::Scroll(_) | Action::Expand | Action::Collapse)
        && let super::wire::Selector::Ref(number) = &work.selector {
        element["ref"] = json!(number);
    }
    element
}

/// An action as the person is told of it.
fn describe(action: &Action) -> Value {
    match action {
        Action::Key(key) => json!({"kind":"key","key":key}),
        Action::Scroll(lines) => json!({ "kind": action.word(), "lines": lines }),
        Action::SetValue(text) => json!({ "kind": action.word(), "chars": text.chars().count() }),
        other => json!({ "kind": other.word() }),
    }
}
