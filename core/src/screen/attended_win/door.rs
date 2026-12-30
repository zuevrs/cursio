//! The Windows platform of the host: the door that the host drives when a person lends a Windows window.
//!
//! `attended::Live` lends a window through a `Platform`. On the Mac its door speaks the dialect that `link::Mac` writes and reads: the tree is an outline in a string, a look is
//! told by its frame and generation, `show` and `act` name the element that a look found, and a refusal has the relay's words. This is the door that speaks that dialect for this
//! adapter and nothing else: it puts the relay's requests into boundary version 1 (`handle`) and the adapter's answers back, and it keeps what the adapter cannot know of the host.
//! It does not decide what may be done: whatever it lets through the adapter checks again, and where the two differ the refusal is the adapter's.
//!
//! What it holds, and nothing is served without it:
//! - The person's yes. `arm` takes the thread, the lease, the window, whether the lease may act, and until when. A request of another thread, lease or window, of a generation
//!   that is not the one `pick` named, of a scope that is not the window, or after the end of the time, is refused here and never reaches the adapter; a lease that was lent for
//!   looking cannot act, whatever the adapter would do; nothing is served before `arm`, and nothing after `disarm`, `revoke` or a stop.
//! - The generation. The host names a lease's generation once, when the window is picked, and a reply that names another one ends its lease. The adapter counts a new one at each
//!   resume. The door keeps the host's word and the adapter's beside each other, and moves the adapter's only after a resume that the person allowed (`allow_resume`, once).
//! - The holds. A go on is for the holds that were asked for before it: a pause that comes after it takes it back, and one that comes while the lease is handed back holds it again.
//!   A lease is made after the window is picked, and what the person did in between is the lease's: a stop that came ends it before it is armed, and a pause that came holds it from the start.
//! - The tree that it told last. The controller finds an element by a look that carries a selector and the frame, before it points or acts; the door answers that look from the tree
//!   it told, so that no second read is made between the look and the act and the frame that the host holds is the adapter's own.
//! - Where the lease stands, for the host's `poll`: what the adapter said of its own lease in a refusal (held because the window left the front, ended because the program was
//!   replaced) is the platform's `standing`. A window that is gone, or whose number another window has now, ends the lease at the poll with no request made (`watch`).
//! - Where the lent window stands on the screen, for the same poll (`window_place`): the host tells its strip of a window that was moved or resized, so that what the strip drew for the
//!   old place is taken off. Only the window of the lease that is armed is read, by the name that `arm` was given, and only while the adapter holds that lease at the generation that the
//!   door holds for it; a window that is not that window any more, is not on a monitor, or cannot be placed says none. Reading it asks the adapter for no look and changes no hold, question
//!   or yes, and it never waits for a request that is being served.
//!
//! The relay's `act` is the act of what was found, and the adapter acts only on what it showed: the door shows the element and acts on it at once. The person's yes for that act is
//! the host's (its policy asks before the request is made, and the lease must have been lent to act), and a pause or a stop that comes between the two is the adapter's to honour,
//! as it does.

use super::backend::{Backend, Process};
use super::geometry::{self, Geometry};
use super::identity::{self, Identity};
use super::revoke::State;
use super::{ADAPTER, Adapter, handle, wire};
use crate::screen::attended::{PausedBy, Picked, Platform, Rect, Standing};
use crate::unpoisoned::Locked as _;
use serde_json::{Map, Value, json};
use std::sync::{Mutex, OnceLock, TryLockError};
use std::time::Instant;

/// Milliseconds since the first time that anyone asked, on the one steady clock of the program: the gate's time (`Boundary::now`) and the system's own (`system::System`) are this, so that a time
/// that one of them stamped is read by the other as it was.
pub(super) fn program_ms() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    u64::try_from(START.get_or_init(Instant::now).elapsed().as_millis()).unwrap_or(u64::MAX)
}

/// The generation word of a lease that was just made. The host names a lease's generation when the window is picked, before any look; the adapter's first one is this
/// (`Binding::generation_word`, counted from 1), and `arm` has the first look say so.
pub(super) const FIRST_GENERATION: &str = "g1";

/// What the door stands in front of: the adapter's boundary, and the two facts of the system that a pick and the person's time ask for.
pub(super) trait Gate: Send + Sync {
    /// One request of boundary version 1 in, one answer out.
    fn call(&self, request: &Value) -> Value;

    fn act_before(&self, request: &Value, until: u64) -> Value {
        if self.now() >= until {
            return no("expired", "the lease ended");
        }
        self.call(request)
    }

    /// What the window with this number is, if the system knows it and the program that owns it.
    fn name(&self, window: u32) -> Option<Named>;

    /// Whether the window that a lease named (`Identity::token`) is still that window: it is there, it is a top-level one, and it is the one of the same program that started when it
    /// did. A window that is hidden, minimized or behind another is still there. Nothing is looked into. A gate that cannot say takes it to be there, and the adapter says otherwise to
    /// the next request of the lease.
    fn is_there(&self, _window: &str) -> bool {
        true
    }

    /// Where the window that the lease `lease` was lent for (`window` is its name, `generation` the adapter's word for the lease) stands on the screen now, in the physical pixels of the virtual
    /// screen that the adapter counts in, or none: the adapter does not hold that lease at that generation, the window is not that window now, is not on a monitor, or cannot be placed, or the
    /// gate cannot say. Nothing is looked into and nothing is asked of any other window. It never waits for a request that is being served: it says none, and is asked again at the next poll.
    fn place(&self, _lease: &str, _window: &str, _generation: &str) -> Option<Rect> {
        None
    }

    /// Milliseconds, never going back.
    fn now(&self) -> u64;

    fn front(&self, _armed: &Armed, _intent: Focus) -> Option<bool> {
        None
    }
}

/// A window as a lease for it would name it, and as the person is told of it.
pub(super) struct Named {
    pub token: String,
    pub app: String,
    pub title: String,
}

impl<B: Backend> Adapter<B> {
    /// What the window with this number is: its name for a lease, the program's name without its folder and `.exe`, and its title, made safe to say.
    pub(super) fn named(&self, window: u32) -> Option<Named> {
        let facts = self.backend.window(u64::from(window))?;
        let Process::Alive(process) = self.backend.process(facts.pid) else { return None };
        Some(Named { token: Identity::of(&facts, &process).token(), app: app_of(&process.image), title: wire::tidy(&facts.title) })
    }

    /// Whether `token` still names the window that it was made for (`Gate::is_there`).
    pub(super) fn is_there(&self, token: &str) -> bool {
        Identity::parse(token).is_ok_and(|named| identity::verify(&self.backend, &named, None).is_ok())
    }

    /// Where the window that the lease `lease` was made for stands now (`Gate::place`): the one window that `window` names, in the physical pixels of the virtual screen, and only while this
    /// adapter holds the lease (not ended) at `generation`. The window is asked after as it is before every look: the same handle, program, start and thread, a top-level window. A window that
    /// is hidden, minimized or on another desktop is not on the screen, and neither is one that is on no monitor; nor is a place believed where the program does not count in the real pixels
    /// of every monitor, the monitors cannot be, or the window's scale cannot be told (`geometry`). No other window is read, and no tree.
    pub(super) fn place_of(&self, lease: &str, window: &str, generation: &str) -> Option<Rect> {
        let binding = self.bindings.get(lease)?;
        if binding.generation_word() != generation || matches!(binding.state, State::Revoked(_)) {
            return None;
        }
        let super::revoke::Place::Window { identity, class } = &binding.place else { return None };
        if identity.token() != window {
            return None;
        }
        let live = identity::verify(&self.backend, identity, Some(class)).ok()?;
        if !live.window.visible || live.window.minimized || live.window.cloaked || geometry::counted(&self.backend).is_err() {
            return None;
        }
        let place = Geometry::of(&live.window, self.backend.monitors()).ok()?.window;
        Some(Rect { x: f64::from(place.x), y: f64::from(place.y), w: f64::from(place.w), h: f64::from(place.h) })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Focus {
    Grant,
    Resume,
    Switch,
    Poll,
}

impl<B: Backend> Adapter<B> {
    /// A handover never changes the lease. Verify the exact window again after
    /// Windows has processed activation, even if it reported success.
    pub(super) fn front_for(&self, armed: &Armed, intent: Focus) -> bool {
        use super::revoke::Place;
        if !armed.acts || self.backend.now() >= armed.until || self.halts.waiting() {
            return false;
        }
        let Some(binding) = self.bindings.get(&armed.lease) else { return false };
        let Place::Window { identity, class } = &binding.place else { return false };
        let permitted = match intent {
            Focus::Grant => matches!(binding.state, State::Active),
            Focus::Resume => matches!(binding.state, State::Paused(_)),
            Focus::Switch | Focus::Poll => matches!(binding.state, State::Active | State::Paused(_)),
        };
        if !permitted || binding.thread != armed.thread || binding.generation_word() != armed.inside || identity.token() != armed.window {
            return false;
        }
        let backend = &self.backend;
        if intent == Focus::Poll {
            return backend.foreground() == Some(identity.hwnd) && identity::verify(backend, identity, Some(class)).is_ok();
        }
        let Ok((live, _)) = super::ops::vouched(backend, identity, Some(class), false) else { return false };
        if intent != Focus::Grant && backend.foreground() != Some(identity.hwnd) && live.window.enabled
            && !self.halts.waiting() && backend.now() < armed.until {
            backend.hand_back(&live.window, armed.until);
        }
        super::ops::vouched(backend, identity, Some(class), true).is_ok() && !self.halts.waiting() && backend.now() < armed.until
    }
}

/// The shipped gate carries the host deadline across the adapter lock.
pub(super) struct Boundary;

impl Gate for Boundary {
    fn call(&self, request: &Value) -> Value {
        handle(request)
    }

    fn act_before(&self, request: &Value, until: u64) -> Value {
        let mut adapter = ADAPTER.locked();
        adapter.until = until;
        let reply = super::dispatch(&mut *adapter, request);
        adapter.until = u64::MAX;
        reply
    }

    fn name(&self, window: u32) -> Option<Named> {
        ADAPTER.locked().named(window)
    }

    fn is_there(&self, window: &str) -> bool {
        ADAPTER.locked().is_there(window)
    }

    fn place(&self, lease: &str, window: &str, generation: &str) -> Option<Rect> {
        // A request that the adapter is serving holds it, and the host's poll does not wait for that: it is told none, and asks again at its next tick.
        let adapter = match ADAPTER.try_lock() {
            Ok(adapter) => adapter,
            Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
            Err(TryLockError::WouldBlock) => return None,
        };
        adapter.place_of(lease, window, generation)
    }

    fn front(&self, armed: &Armed, intent: Focus) -> Option<bool> {
        let adapter = if intent == Focus::Poll {
            match ADAPTER.try_lock() {
                Ok(adapter) => adapter,
                Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
                Err(TryLockError::WouldBlock) => return None,
            }
        } else {
            ADAPTER.locked()
        };
        Some(adapter.front_for(armed, intent))
    }

    fn now(&self) -> u64 {
        program_ms()
    }
}

/// Who is lent what, and until when: the person's yes as `arm` took it.
#[derive(Clone)]
pub(super) struct Armed {
    epoch: u64,
    thread: String,
    lease: String,
    window: String,
    /// The generation as the host holds it.
    generation: String,
    /// The generation as the adapter counts it now.
    inside: String,
    acts: bool,
    until: u64,
}

/// An element of the tree that was told, as the door keeps it to find the element that a request names.
#[derive(Clone)]
struct Elem {
    number: usize,
    role: String,
    name: String,
    enabled: bool,
    secure: bool,
    viewport: Option<Value>,
    actions: Vec<String>,
}

impl Elem {
    /// Point and press must agree even when a dropdown also implements Invoke.
    fn press(&self) -> Option<&'static str> {
        let offers = |kind: &str| self.actions.iter().any(|action| action == kind);
        match self.role.as_str() {
            "CheckBox" if offers("toggle") => Some("toggle"),
            "RadioButton" if offers("select") => Some("select"),
            _ => ["expand", "collapse", "invoke"].into_iter().find(|kind| offers(kind)),
        }
    }
}

/// The tree that was told last, and the frame that the adapter gave it.
struct Seen {
    frame: String,
    elements: Vec<Elem>,
}

struct Inner {
    /// Counts the leases that were armed and let go of, so that what was started for one that was let go of changes nothing.
    epoch: u64,
    /// Counts the holds that were asked for, so that a go on that is being handed back, or a lease that is being made, knows whether the work was held while it was under way.
    holds: u64,
    /// The epoch and the holds as they stood when the window was picked: the lease that `arm` makes next is for what the person had said and done till then, and for nothing after.
    picked: Option<(u64, u64, String)>,
    armed: Option<Armed>,
    seen: Option<Seen>,
    /// The person said go on, and no resume has used it. A hold that comes after takes it back: it was for what was held before.
    allowed: bool,
    standing: Standing,
}

/// The platform of the host for this adapter.
pub(super) struct Door<G: Gate> {
    gate: G,
    inner: Mutex<Inner>,
}

impl<G: Gate> Door<G> {
    pub(super) fn new(gate: G) -> Self {
        Door { gate, inner: Mutex::new(Inner { epoch: 0, holds: 0, picked: None, armed: None, seen: None, allowed: false, standing: Standing::Idle }) }
    }

    /// A request is for what the person lent, now: the door is armed, the lease is not ended or (but for a resume) held, the time is not over, and the thread, the lease, the
    /// window, the scope and the generation are the ones that were lent. What is refused here never reaches the adapter.
    fn vet(&self, request: &Map<String, Value>, resuming: bool) -> Result<Armed, Value> {
        let (armed, standing) = {
            let inner = self.inner.locked();
            (inner.armed.clone(), inner.standing)
        };
        let Some(armed) = armed.filter(|_| standing != Standing::Revoked) else {
            return Err(if standing == Standing::Revoked {
                no("revoked", "the person took the lease back")
            } else {
                no("not_armed", "the person has not lent a window")
            });
        };
        if self.gate.now() >= armed.until {
            self.end(&armed, Standing::Revoked);
            return Err(no("expired", "the time that the window was lent for is over"));
        }
        if matches!(standing, Standing::Paused(_)) && !resuming {
            return Err(no("paused", "the work is held until the person hands it back"));
        }
        let said = |key: &str| request.get(key).and_then(Value::as_str);
        if said("thread") != Some(armed.thread.as_str()) || said("lease") != Some(armed.lease.as_str()) || said("window") != Some(armed.window.as_str()) {
            return Err(no("context_mismatch", "that is not the thread, the lease or the window that the person lent"));
        }
        if said("scope") != Some("window") {
            return Err(no("scope", "a window was lent, and nothing wider"));
        }
        if (said("op") == Some("act") || request.contains_key("generation")) && said("generation") != Some(armed.generation.as_str()) {
            return Err(no("stale_frame", "that is not the generation of this lease"));
        }
        Ok(armed)
    }

    /// The request that the adapter is given for a lease: `extra` is what the operation takes besides the lease's own keys.
    fn request(armed: &Armed, op: &str, extra: Value) -> Value {
        let mut request = json!({
            "v": 1, "op": op, "thread": armed.thread, "lease": armed.lease, "window": armed.window, "scope": "window", "generation": armed.inside,
        });
        if let (Some(request), Some(extra)) = (request.as_object_mut(), extra.as_object()) {
            request.extend(extra.clone());
        }
        request
    }

    /// Ends what is armed: the adapter's lease is stopped, whatever it shows is dropped, and what the door holds is let go of. It does not wait for anything.
    fn end(&self, armed: &Armed, standing: Standing) {
        {
            let mut inner = self.inner.locked();
            if inner.epoch == armed.epoch {
                inner.epoch += 1;
                inner.armed = None;
                inner.seen = None;
                inner.allowed = false;
                inner.standing = standing;
            }
        }
        self.gate.call(&json!({ "v": 1, "op": "stop", "thread": armed.thread, "lease": armed.lease }));
    }

    /// The adapter's refusal, in the relay's words, and what it says of its own lease taken into where the lease stands.
    fn refused(&self, armed: &Armed, reply: &Value) -> Value {
        let evidence = reply.get("evidence");
        let code = evidence.and_then(|evidence| evidence.get("code")).and_then(Value::as_str).unwrap_or_default();
        let reason = reply.get("reason").and_then(Value::as_str).unwrap_or("the adapter did not do it");
        let standing = match (evidence.and_then(|evidence| evidence.get("lease")).and_then(Value::as_str), code) {
            (Some("revoked"), _) => Some(Standing::Revoked),
            (Some("paused"), "paused") => Some(Standing::Paused(PausedBy::Asked)),
            (Some("paused"), _) => Some(Standing::Paused(PausedBy::Focus)),
            _ => None,
        };
        {
            let mut inner = self.inner.locked();
            if inner.epoch == armed.epoch {
                if let Some(standing) = standing {
                    inner.standing = standing;
                }
                // What the adapter did not take, or no longer stands by, is not what the next request may name.
                if standing.is_some() || !matches!(word_of(code), "failed" | "no_element" | "ambiguous" | "secret_field" | "bad_request") {
                    inner.seen = None;
                }
            }
        }
        // A window that is not in front, hidden or covered holds the lease: the relay has one word for a hold that the person did not ask for.
        let word = match (standing, word_of(code)) {
            (Some(Standing::Paused(_)), "failed") => "interrupted",
            (_, word) => word,
        };
        if code == "perform_failed" { return no("unconfirmed", reason) }
        let mut reply = no(word, reason);
        if matches!(code, "minimized" | "not_foreground" | "password" | "window_timeout") {
            reply["evidence"]["cause"] = json!(code);
            reply["evidence"]["next"] = json!("pause_and_inspect");
        }
        reply
    }

    /// The adapter speaks of another window or another generation than the one that was lent: the lease ends here and now.
    fn unconfirmed(&self, armed: &Armed) -> Value {
        self.end(armed, Standing::Revoked);
        no("window_gone", "the adapter did not speak of the window that the person lent")
    }

    /// Whether an answer of the adapter is of the lent window, and of the generation that the adapter holds.
    fn confirms(armed: &Armed, reply: &Value) -> bool {
        let evidence = reply.get("evidence");
        let said = |key: &str| evidence.and_then(|evidence| evidence.get(key)).and_then(Value::as_str);
        said("window") == Some(armed.window.as_str()) && said("generation") == Some(armed.inside.as_str())
    }

    fn look(&self, request: &Map<String, Value>) -> Value {
        let armed = match self.vet(request, false) {
            Ok(armed) => armed,
            Err(refusal) => return refusal,
        };
        if request.contains_key("selector") {
            return self.find(request, &armed);
        }
        // A refresh may fail or block. Its predecessor no longer answers
        // selector requests, even if a provider later restores the old layout.
        {
            let mut inner = self.inner.locked();
            if inner.epoch != armed.epoch || inner.standing != Standing::Running {
                return no("stopped", "the lease changed while the window was read");
            }
            inner.seen = None;
        }
        let reply = self.gate.call(&Self::request(&armed, "preview", json!({})));
        if !is_ok(&reply) {
            return self.refused(&armed, &reply);
        }
        // The provider may have blocked while the person stopped or the lease expired.
        match self.vet(request, false) {
            Ok(current) if current.epoch == armed.epoch => {}
            Ok(_) => return no("revoked", "the lease changed while the window was read"),
            Err(refusal) => return refusal,
        }
        if !Self::confirms(&armed, &reply) {
            return self.unconfirmed(&armed);
        }
        let frame = reply.get("evidence").and_then(|evidence| evidence.get("frame")).and_then(Value::as_str);
        let Some((frame, outline)) = frame.zip(reply.get("tree").and_then(outline_of)) else {
            return no("failed", "the adapter's look has no frame, or a tree that the door cannot read");
        };
        {
            let mut inner = self.inner.locked();
            if inner.epoch != armed.epoch || inner.standing != Standing::Running {
                return no("stopped", "the lease changed while the window was read");
            }
            inner.seen = Some(Seen { frame: frame.to_string(), elements: outline.elements.clone() });
        }
        let evidence = json!({
            "state": "running", "window": armed.window, "generation": armed.generation, "frame": frame, "app": outline.app, "title": outline.title,
            "elements": outline.elements.len(),
        });
        json!({ "ok": true, "reason": "looked", "tree": outline.text, "evidence": evidence })
    }

    /// The look that finds an element (a selector with the frame of the tree): answered from the tree that was told, not from the window. The controller takes the answer for a
    /// look only if it names the lease's generation and the frame that it asked about, and says what the element is.
    fn find(&self, request: &Map<String, Value>, armed: &Armed) -> Value {
        match self.found(request) {
            Ok((elem, frame)) => {
                let evidence = json!({ "state": "running", "window": armed.window, "generation": armed.generation, "frame": frame, "element": facts_of(&elem) });
                json!({ "ok": true, "reason": "found", "evidence": evidence })
            }
            Err(refusal) => refusal,
        }
    }

    /// The element that a request names, in the tree that was told last, if the request is about that tree.
    fn found(&self, request: &Map<String, Value>) -> Result<(Elem, String), Value> {
        let inner = self.inner.locked();
        let Some(seen) = inner.seen.as_ref() else {
            return Err(no("needs_lookup", "nothing is known of the window since the lease began or it last changed: look first"));
        };
        if request.get("frame").and_then(Value::as_str) != Some(seen.frame.as_str()) {
            return Err(no("stale_frame", "that is not the tree that was told last: look again"));
        }
        let selector = request.get("selector").unwrap_or(&Value::Null);
        select(seen, selector).map(|elem| (elem.clone(), seen.frame.clone()))
    }

    fn point(&self, request: &Map<String, Value>) -> Value {
        let armed = match self.vet(request, false) {
            Ok(armed) => armed,
            Err(refusal) => return refusal,
        };
        let (elem, frame) = match self.found(request) {
            Ok(found) => found,
            Err(refusal) => return refusal,
        };
        if elem.secure {
            return no("secret_field", "that field is typed by the person");
        }
        // What is shown is what the element can be asked to do, the plainest first; a field that is only written to has nothing to show.
        let Some(action) = elem.press().or_else(|| {
            ["toggle", "select", "focus"].into_iter().find(|kind| elem.actions.iter().any(|have| have == kind))
        }) else {
            return no("failed", "that element has nothing to point at");
        };
        let reply = self.gate.call(&Self::request(&armed, "show", json!({ "frame": frame, "selector": { "ref": elem.number }, "action": { "kind": action } })));
        if !is_ok(&reply) {
            return self.refused(&armed, &reply);
        }
        // Pointing changes nothing in the window: the tree that was told is still the one to pick from, and the host keeps the frame of the reply.
        let evidence = json!({
            "state": "running", "window": armed.window, "generation": armed.generation, "frame": frame, "element": facts_of(&elem), "highlight": { "ref": elem.number },
        });
        json!({ "ok": true, "reason": "pointed", "evidence": evidence })
    }

    /// An expired or recycled ticket cannot be upgraded into a lease.
    pub(super) fn matches_pick(&self, hwnd: u32, token: &str) -> bool {
        let fresh = self.inner.locked().picked.as_ref().is_some_and(|(_, _, selected)| selected == token);
        fresh && self.gate.name(hwnd).is_some_and(|named| named.token == token)
    }

    fn work(&self, request: &Map<String, Value>) -> Value {
        let armed = match self.vet(request, false) {
            Ok(armed) => armed,
            Err(refusal) => return refusal,
        };
        if !armed.acts {
            return no("view_only", "the window was lent to be looked at, and not to be worked");
        }
        let (word, action) = match request.get("action").and_then(Value::as_str) {
            Some("press") => ("press", Value::Null),
            Some(kind @ ("expand" | "collapse")) => (kind, json!({ "kind": kind })),
            Some("key") => match request.get("key").and_then(Value::as_str) {
                Some(key) if crate::screen::attended_guard::canonical_key(key) => ("key", json!({"kind":"key","key":key})),
                _ => return no("bad_request", "unsupported key"),
            },
            Some("scroll") => match request.get("lines").and_then(Value::as_i64) {
                Some(lines @ (-1 | 1)) => ("scroll", json!({ "kind": "scroll", "lines": lines })),
                _ => return no("bad_request", "scroll requires one step up or down"),
            },
            Some("focus") => ("focus", json!({ "kind": "focus" })),
            Some("set_value") => {
                let Some(text) = request.get("text").and_then(Value::as_str).filter(|text| !text.is_empty()) else {
                    return no("bad_request", "a replacement needs text");
                };
                ("set_value", json!({ "kind": "set_value", "text": text }))
            }
            _ => return no("bad_request", "unsupported window action"),
        };
        if word != "scroll" && request.contains_key("lines") {
            return no("bad_request", "only a scroll takes lines");
        }
        if word != "set_value" && request.contains_key("text") {
            return no("bad_request", "only a replacement takes text");
        }
        let (elem, frame) = match self.found(request) {
            Ok(found) => found,
            Err(refusal) => return refusal,
        };
        if elem.secure {
            return no("secret_field", "that field is typed by the person");
        }
        let action = if word == "press" {
            let Some(kind) = elem.press() else {
                return no("failed", "that element did not offer this action in the last look");
            };
            json!({ "kind": kind })
        } else {
            action
        };
        if word != "press" {
            if request.keys().any(|key| !(word == "scroll" && key == "lines") && !(word == "key" && key == "key") && !matches!(key.as_str(),
                "v" | "op" | "scope" | "thread" | "window" | "lease" | "generation" | "frame" | "selector" | "expected" | "action" | "text")) {
                return no("bad_request", "unsupported action field");
            }
            let Some(expected) = request.get("expected") else {
                return no("bad_request", "the host must identify the approved control");
            };
            if word == "scroll" {
                let Some(rect) = elem.viewport.as_ref().and_then(Value::as_array).filter(|rect| rect.len() == 4) else {
                    return no("failed", "look again for a visible scroll control");
                };
                if !elem.enabled || ["x", "y", "w", "h"].iter().zip(rect).any(|(key, value)| {
                    value.as_f64().is_none_or(|at| !at.is_finite() || expected["rect"][*key].as_f64() != Some(at))
                }) {
                    return no("tree_mismatch", "the reviewed viewport changed");
                }
            }
            if word == "set_value" && elem.role != "Edit" {
                return no("bad_request", "only an edit control takes a replacement");
            }
            if expected.get("role").and_then(Value::as_str) != Some(elem.role.as_str())
                || expected.get("label").and_then(Value::as_str) != Some(elem.name.as_str()) {
                return no("tree_mismatch", "look again before acting on this control");
            }
        }
        if !elem.actions.iter().any(|offered| action["kind"] == offered.as_str()) {
            return no("failed", "that element did not offer this action in the last look");
        }
        let both = json!({ "frame": frame, "selector": { "ref": elem.number }, "action": action });
        let shown = self.gate.call(&Self::request(&armed, "show", both.clone()));
        if !is_ok(&shown) {
            return self.refused(&armed, &shown);
        }
        let confirmed = |reply: &Value| {
            let facts = &reply["evidence"];
            (word != "key" || facts["action"] == action) && Self::confirms(&armed, reply) && facts["frame"] == frame && facts["action"]["kind"] == action["kind"]
                && (!matches!(action["kind"].as_str(), Some("expand" | "collapse")) || facts["element"]["ref"] == elem.number)
                && (word != "scroll" || (facts["action"] == action && facts["element"]["ref"] == elem.number
                    && elem.viewport.as_ref() == facts["element"].get("at")))
                && facts["element"]["role"] == elem.role && facts["element"]["name"] == elem.name
        };
        if !confirmed(&shown) {
            return self.unconfirmed(&armed);
        }
        // Showing can block in the provider. Consent may have expired or been withdrawn meanwhile.
        match self.vet(request, false) {
            Ok(now) if now.epoch == armed.epoch && now.inside == armed.inside => {}
            Ok(_) => return no("stopped", "the lease changed while the element was shown"),
            Err(refusal) => return refusal,
        }
        // Claim this observation once. A concurrent refresh, hold or re-arm
        // must not authorize work on its replacement or lose its new frame.
        {
            let mut inner = self.inner.locked();
            if inner.epoch != armed.epoch || inner.standing != Standing::Running
                || inner.seen.as_ref().is_none_or(|seen| seen.frame != frame) {
                return no("stale_frame", "look again before acting");
            }
            inner.seen = None;
        }
        #[cfg(all(windows, feature = "windows-automation", not(any(test, test_support))))]
        if super::platform::interrupted() { return no("stale_frame", "look again before acting") }
        let done = self.gate.act_before(&Self::request(&armed, "act", both), armed.until);
        if !is_ok(&done) {
            return self.refused(&armed, &done);
        }
        if !confirmed(&done) || done["evidence"]["mode"] != "live" {
            return self.unconfirmed(&armed);
        }
        // An in-flight provider can return after revocation. Never publish a
        // successful step into another lease or a held thread.
        match self.vet(request, false) {
            Ok(now) if now.epoch == armed.epoch && now.inside == armed.inside => {}
            Ok(_) => return no("revoked", "the lease changed during the call"),
            Err(refusal) => return refusal,
        }
        let mut evidence = json!({
            "state": "running", "window": armed.window, "generation": armed.generation, "element": facts_of(&elem),
            "acted": { "action": word, "replay": false, "element": facts_of(&elem) },
        });
        if word == "scroll" {
            evidence["frame"] = json!(frame);
            evidence["acted"]["lines"] = action["lines"].clone();
        }
        let reason = if word == "press" { "pressed" } else { "done" };
        json!({ "ok": true, "reason": reason, "evidence": evidence })
    }

    /// A pause is not refused and does not ask who asks: whatever is armed is held, and whatever the adapter shows is dropped. A go on that was said before it is not for what is held now.
    fn hold(&self) -> Value {
        let armed = {
            let mut inner = self.inner.locked();
            inner.holds += 1;
            inner.allowed = false;
            inner.seen = None;
            if inner.armed.is_some() && !matches!(inner.standing, Standing::Revoked | Standing::Paused(_)) {
                inner.standing = Standing::Paused(PausedBy::Asked);
            }
            inner.armed.clone()
        };
        self.gate.call(&halt("pause", armed.as_ref()));
        json!({ "ok": true, "reason": "paused", "evidence": { "state": "paused" } })
    }

    /// A stop is not refused either: the lease ends for good, here and in the adapter.
    fn stop(&self) -> Value {
        let armed = self.inner.locked().armed.clone();
        match armed {
            Some(armed) => self.end(&armed, Standing::Revoked),
            None => {
                self.gate.call(&halt("stop", None));
            }
        }
        json!({ "ok": true, "reason": "stopped", "evidence": { "state": "stopped" } })
    }

    /// Hands a held lease back, once, if the person said go on. The host's generation stays what it was; the adapter's moves on.
    fn resume(&self, request: &Map<String, Value>) -> Value {
        let armed = match self.vet(request, true) {
            Ok(armed) => armed,
            Err(refusal) => return refusal,
        };
        // The person's go on is used here, once, and is for the holds that were asked for before it.
        let held_at = {
            let mut inner = self.inner.locked();
            std::mem::take(&mut inner.allowed).then_some(inner.holds)
        };
        let Some(held_at) = held_at else {
            return no("paused", "only the person hands a held lease back, and they have not said so");
        };
        if armed.acts {
            self.gate.front(&armed, Focus::Resume);
        }
        let reply = self.gate.call(&Self::request(&armed, "resume", json!({})));
        if !is_ok(&reply) {
            return self.refused(&armed, &reply);
        }
        if self.gate.now() >= armed.until {
            self.end(&armed, Standing::Revoked);
            return no("expired", "the time that the window was lent for is over");
        }
        let Some(next) = reply.get("evidence").and_then(|evidence| evidence.get("generation")).and_then(Value::as_str) else {
            return no("failed", "the adapter handed the lease back without a generation");
        };
        let held_again = {
            let mut inner = self.inner.locked();
            if inner.epoch == armed.epoch {
                if let Some(held) = inner.armed.as_mut() {
                    held.inside = next.to_string();
                }
                inner.seen = None;
                let again = inner.holds != held_at;
                inner.standing = if again { Standing::Paused(PausedBy::Asked) } else { Standing::Running };
                again
            } else {
                return no("revoked", "the person took the lease back");
            }
        };
        if held_again {
            // The work was held again while it was being handed back: what the adapter took back is held again, as it is here, and the person's go on is for the next hold.
            self.gate.call(&halt("pause", Some(&armed)));
            return no("paused", "the work was held again while it was being handed back");
        }
        json!({ "ok": true, "reason": "went on", "evidence": { "state": "running", "window": armed.window, "generation": armed.generation } })
    }
}

impl<G: Gate> Platform for Door<G> {
    fn windows_action(&self, call: &Value) -> Option<Value> {
        super::windows_link::action(self, call)
    }

    fn call(&self, request: &Value) -> Value {
        let Some(request) = request.as_object() else { return no("bad_request", "a request is an object") };
        let op = request.get("op").and_then(Value::as_str);
        // As in the adapter, a pause or a stop is read first and loosely: no request can be made that does not end the work, and that the work does not stop for.
        match op {
            Some("pause") => return self.hold(),
            Some("stop") => return self.stop(),
            _ => {}
        }
        if request.get("v").and_then(Value::as_u64) != Some(1) {
            return no("bad_request", "this door speaks version 1");
        }
        match op {
            Some("preview") => self.look(request),
            Some("show") => self.point(request),
            Some("act") => self.work(request),
            Some("resume") => self.resume(request),
            _ => no("bad_request", "the door looks, points, presses, holds, stops and hands back, and does nothing else"),
        }
    }

    fn pick(&self, window: u32) -> Result<Picked, String> {
        let named = self.gate.name(window).ok_or_else(|| "that is not a window that a program of this user has open".to_string())?;
        {
            let mut inner = self.inner.locked();
            inner.picked = Some((inner.epoch, inner.holds, named.token.clone()));
        }
        Ok(Picked { window: named.token, generation: FIRST_GENERATION.to_string(), app: named.app, title: named.title })
    }

    fn arm(&self, thread: &str, lease: &str, picked: &Picked, acts: bool, seconds: u64) -> Result<(), String> {
        if thread.is_empty() || lease.is_empty() || seconds == 0 {
            return Err("a lease is for a thread, and for some time".to_string());
        }
        // What the person did since the window was picked is for the lease that is being made: a stop that came is its end, and a hold that came holds it from the start.
        let (epoch, holds, before) = {
            let mut inner = self.inner.locked();
            let Some(since) = inner.picked.take() else {
                return Err("Choose a window first".into());
            };
            if since.2 != picked.window || picked.generation != FIRST_GENERATION {
                return Err("Choose the window again".into());
            }
            if inner.epoch != since.0 {
                return Err("the person took the lease back while it was being made".to_string());
            }
            // Reserve the epoch before releasing the lock. A stop during replacement must invalidate this pick too.
            inner.epoch += 1;
            (inner.seen, inner.allowed, inner.standing) = (None, false, Standing::Idle);
            (inner.epoch, since.1, inner.armed.take())
        };
        if let Some(before) = before {
            self.gate.call(&halt("stop", Some(&before)));
            if self.inner.locked().epoch != epoch {
                return Err("the person took the lease back while it was being made".into());
            }
        }
        let stopped = |why: &str| {
            self.gate.call(&json!({ "v": 1, "op": "stop", "thread": thread, "lease": lease }));
            Err(why.to_string())
        };
        let until = self.gate.now().saturating_add(seconds.saturating_mul(1000));
        // The first look makes the adapter's lease, and proves that it is for the window that was picked, with the generation that was named.
        let first = self.gate.call(&json!({ "v": 1, "op": "preview", "thread": thread, "lease": lease, "window": picked.window, "scope": "window" }));
        if !is_ok(&first) {
            let why = first.get("reason").and_then(Value::as_str).unwrap_or("the adapter did not look at the window");
            return stopped(why);
        }
        let said = |key: &str| first.get("evidence").and_then(|evidence| evidence.get(key)).and_then(Value::as_str);
        if said("window") != Some(picked.window.as_str()) || said("generation") != Some(picked.generation.as_str()) {
            return stopped("the adapter's lease is not for the window that was picked, or not of the generation that was named");
        }
        if self.gate.now() >= until {
            return stopped("the time that the window was lent for is over");
        }
        let armed = Armed {
            epoch,
            thread: thread.to_string(),
            lease: lease.to_string(),
            window: picked.window.clone(),
            generation: picked.generation.clone(),
            inside: picked.generation.clone(),
            acts,
            until,
        };
        let held = {
            let mut inner = self.inner.locked();
            if inner.epoch != epoch {
                drop(inner);
                return stopped("the person took the lease back while it was being made");
            }
            inner.armed = Some(armed.clone());
            // A hold that came since the window was picked holds the lease from the start: nothing is looked at or done until the person goes on.
            let held = inner.holds != holds;
            inner.standing = if held { Standing::Paused(PausedBy::Asked) } else { Standing::Running };
            held
        };
        if held {
            // The adapter's lease was made by the first look, and the pause that came before it, or while it was made, may not have found it.
            self.gate.call(&halt("pause", Some(&armed)));
        } else if armed.acts {
            self.gate.front(&armed, Focus::Grant);
        }
        Ok(())
    }

    fn disarm(&self) {
        self.let_go(Standing::Idle);
    }

    fn revoke(&self) {
        self.let_go(Standing::Revoked);
    }

    fn allow_resume(&self) {
        let mut inner = self.inner.locked();
        inner.allowed = inner.armed.is_some() && matches!(inner.standing, Standing::Paused(_));
    }

    fn bring_forward(&self) -> Result<(), String> {
        match self.check_front(Focus::Switch) {
            Some(true) => Ok(()),
            _ => Err("Bring the shared window to the front and try again".into()),
        }
    }

    fn lent_app_in_front(&self) -> Option<bool> {
        self.check_front(Focus::Poll)
    }

    fn standing(&self) -> Standing {
        self.watch();
        self.inner.locked().standing
    }

    /// Where the window that is lent stands on the screen now, for the host's poll: the one window of the lease that is armed, whose number (as `pick` was given it) this is, and no other. A lease that
    /// is not armed, one that ended or whose time is over, and a number that is not the lent window's say none, and so does a window that is not the one that was lent, the adapter's lease being at another
    /// generation than the door holds, and a request that the adapter is serving. A lease that is held back says where its window is all the same: nothing is shown, done or handed back by asking.
    fn window_place(&self, window: u32) -> Option<Rect> {
        let (armed, standing) = {
            let inner = self.inner.locked();
            (inner.armed.clone(), inner.standing)
        };
        let armed = armed.filter(|_| standing != Standing::Revoked)?;
        if self.gate.now() >= armed.until || Identity::parse(&armed.window).ok()?.hwnd != u64::from(window) {
            return None;
        }
        let place = self.gate.place(&armed.lease, &armed.window, &armed.inside)?;
        // What was read is for the lease that was armed when it was asked, and for no other: a lease that was let go of or replaced meanwhile is told nothing.
        (self.inner.locked().epoch == armed.epoch).then_some(place)
    }
}

impl<G: Gate> Door<G> {
    fn check_front(&self, intent: Focus) -> Option<bool> {
        let armed = {
            let inner = self.inner.locked();
            if !matches!(inner.standing, Standing::Running | Standing::Paused(_)) {
                return Some(false);
            }
            inner.armed.clone()?
        };
        if !armed.acts || self.gate.now() >= armed.until {
            return Some(false);
        }
        let front = self.gate.front(&armed, intent)?;
        let timely = self.gate.now() < armed.until;
        let inner = self.inner.locked();
        Some(front && inner.epoch == armed.epoch && timely
            && inner.armed.as_ref().is_some_and(|now| now.inside == armed.inside))
    }

    /// Milliseconds on the gate's clock, which never goes back.
    pub(super) fn now(&self) -> u64 {
        self.gate.now()
    }

    /// Ends the lease whose window is gone, or whose number another window has now, at the host's poll: the adapter says so to a request, and a lease that the agent does not ask about
    /// would hold what it was lent until its time was over. A window that is only hidden, minimized or behind another is not ended: the adapter holds the lease when a request finds it so.
    fn watch(&self) {
        let (armed, standing) = {
            let inner = self.inner.locked();
            (inner.armed.clone(), inner.standing)
        };
        let Some(armed) = armed.filter(|_| standing != Standing::Revoked) else { return };
        if self.gate.now() >= armed.until || !self.gate.is_there(&armed.window) {
            self.end(&armed, Standing::Revoked);
        }
    }

    /// The end of the lease, by the person or by the host: nothing that was armed or shown outlives it, and the adapter is asked to stop all that it holds, armed or not.
    fn let_go(&self, standing: Standing) {
        let armed = {
            let mut inner = self.inner.locked();
            inner.epoch += 1;
            (inner.seen, inner.allowed, inner.standing) = (None, false, standing);
            inner.armed.take()
        };
        self.gate.call(&halt("stop", armed.as_ref()));
    }
}

fn is_ok(reply: &Value) -> bool {
    reply.get("ok").and_then(Value::as_bool) == Some(true)
}

/// A refusal, as the relay reads one: the word to branch on is `evidence.code`.
fn no(code: &str, reason: &str) -> Value {
    json!({ "ok": false, "reason": reason, "evidence": { "code": code } })
}

/// A pause or a stop for the lease that is armed, or for all if none is.
fn halt(op: &str, armed: Option<&Armed>) -> Value {
    match armed {
        Some(armed) => json!({ "v": 1, "op": op, "thread": armed.thread, "lease": armed.lease }),
        None => json!({ "v": 1, "op": op }),
    }
}

/// The relay's word for a code of the adapter. What the relay has no word for is `failed`, and the adapter's own words, which are the reason, say the rest.
fn word_of(code: &str) -> &'static str {
    match code {
        "bad_request" | "bad_version" | "bad_op" | "bad_action" | "bad_scope" | "bad_selector" | "bad_token" => "bad_request",
        "no_lease" => "not_armed",
        "too_many_leases" => "busy",
        "lease_other_thread" | "lease_other_window" | "lease_other_display" | "scope_mismatch" | "mode_mismatch" => "context_mismatch",
        "view_only" => "view_only",
        "paused" => "paused",
        "halted" | "window_timeout" => "interrupted",
        "revoked" => "revoked",
        // The window is not the one that was lent, or is not there: the host ends its lease on this word.
        "window_gone" | "process_gone" | "process_replaced" | "window_reused" | "not_top_level" | "display_gone" => "window_gone",
        "ambiguous" => "ambiguous",
        "own_window" => "own_window",
        // The tree that the request is about is not the window's now: look again.
        "stale_frame" | "stale_generation" | "expired" | "not_shown" => "stale_frame",
        "display_changed" => "display_changed",
        "element_changed" | "element_gone" => "tree_mismatch",
        "not_found" | "offscreen_element" => "no_element",
        "password" => "secret_field",
        _ => "failed",
    }
}

/// The name of a program without its folder and its `.exe`: what the host's guard knows Cursio's own window by.
pub(super) fn app_of(image: &str) -> String {
    let name = wire::tidy(image);
    let name = name.rsplit(['\\', '/']).next().unwrap_or_default();
    let stem = match name.len().checked_sub(4).filter(|at| name.is_char_boundary(*at)) {
        Some(at) if name[at..].eq_ignore_ascii_case(".exe") => &name[..at],
        _ => name,
    };
    stem.to_string()
}

fn facts_of(elem: &Elem) -> Value {
    let mut facts = json!({ "ref": elem.number, "role": elem.role, "label": elem.name, "enabled": elem.enabled, "secure": elem.secure });
    if let Some(viewport) = &elem.viewport {
        facts["viewport"] = viewport.clone();
    }
    facts
}

/// The element that a selector names in a tree that was told: by its number, or by its role and its label (`nth` of several, from 0).
fn select<'a>(seen: &'a Seen, selector: &Value) -> Result<&'a Elem, Value> {
    let none = || no("no_element", "no element of the tree that was told is like that");
    if let Some(number) = selector.get("ref") {
        if selector.as_object().is_none_or(|fields| fields.len() != 1) {
            return Err(no("bad_request", "name one element by reference"));
        }
        let number = number.as_u64().or_else(|| number.as_str().and_then(|word| word.parse().ok())).and_then(|number| usize::try_from(number).ok());
        return number.and_then(|number| seen.elements.iter().find(|elem| elem.number == number)).ok_or_else(none);
    }
    let (Some(role), Some(label)) = (selector.get("role").and_then(Value::as_str), selector.get("label").and_then(Value::as_str)) else {
        return Err(no("bad_request", "an element is named by its number, or by its role and its label"));
    };
    if selector.as_object().is_none_or(|fields| fields.keys().any(|key| !matches!(key.as_str(), "role" | "label" | "nth"))) {
        return Err(no("bad_request", "name the element by role and label"));
    }
    if selector.get("nth").is_some_and(|nth| !nth.is_u64()) {
        return Err(no("bad_request", "choose an element by a nonnegative index"));
    }
    let like: Vec<&Elem> = seen.elements.iter().filter(|elem| elem.role.eq_ignore_ascii_case(role) && elem.name == label).collect();
    match (selector.get("nth").and_then(Value::as_u64), like.as_slice()) {
        (_, []) => Err(none()),
        (Some(nth), like) => usize::try_from(nth).ok().and_then(|nth| like.get(nth).copied()).ok_or_else(none),
        (None, [one]) => Ok(one),
        (None, many) => Err(no("ambiguous", &format!("{} elements of the tree are like that: say which, from 0", many.len()))),
    }
}

/// The tree that the adapter told, as the lines that the relay reads, and the elements that go with them.
struct Outline {
    text: String,
    elements: Vec<Elem>,
    app: String,
    title: String,
}

/// One element to a line, two spaces for each level: `[12] Button "Save" enabled`. A field that holds a secret is a `SecureTextField` and has no value; text is quoted, a quote in
/// it is written `\"`, and a backslash is a slash, for the outline does not double one and a label that ends in one would never close.
fn outline_of(tree: &Value) -> Option<Outline> {
    let window = tree.get("window")?;
    let said = |value: &Value, key: &str| value.get(key).and_then(Value::as_str).unwrap_or_default().to_string();
    let quoted = |text: &str| text.replace('\\', "/").replace('"', "\\\"");
    let (mut lines, mut elements) = (Vec::new(), Vec::new());
    for item in tree.get("elements")?.as_array()? {
        let number = usize::try_from(item.get("ref")?.as_u64()?).ok()?;
        let depth = usize::try_from(item.get("depth")?.as_u64()?).ok()?;
        let flag = |key: &str| item.get(key).and_then(Value::as_bool).unwrap_or(false);
        let secure = flag("secure");
        // One word, for the line is read by its spaces.
        let role = if secure { "SecureTextField".to_string() } else { said(item, "role").split_whitespace().collect::<Vec<_>>().join("_") };
        let role = if role.is_empty() { "Unknown".to_string() } else { role };
        let name = said(item, "name");
        let mut line = format!("{}[{number}] {role}", "  ".repeat(depth));
        if !name.is_empty() {
            line.push_str(&format!(" \"{}\"", quoted(&name)));
        }
        if let Some(value) = item.get("value").and_then(Value::as_str).filter(|_| !secure) {
            line.push_str(&format!(" = \"{}\"", quoted(value)));
        }
        let enabled = !flag("disabled");
        line.push_str(if enabled { " enabled" } else { " disabled" });
        if flag("focused") && !secure {
            line.push_str(" focused");
        }
        let actions: Option<Vec<String>> = item.get("actions").and_then(Value::as_array).map(|actions| actions.iter().filter_map(|action| action.as_str().map(str::to_string)).collect());
        let actions = actions.unwrap_or_default();
        if actions.iter().any(|a| a == "expand") && actions.iter().any(|a| a == "collapse") {
            return None;
        }
        let viewport = if enabled && !secure && actions.iter().any(|word| word == "scroll") {
            line.push_str(" scroll");
            item.get("at").cloned()
        } else {
            None
        };
        lines.push(line);
        elements.push(Elem { number, role, name, enabled, secure, viewport, actions });
    }
    let left_out = ["omitted", "foreign"].iter().filter_map(|key| tree.get(key).and_then(Value::as_u64)).sum::<u64>();
    if left_out > 0 {
        lines.push(format!("... ({left_out} more elements left out)"));
    }
    Some(Outline { text: lines.join("\n"), elements, app: app_of(&said(window, "app")), title: said(window, "title") })
}

#[cfg(test)]
mod expansion_tests {
    use super::*;
    use super::super::backend::{Do, Expansion};
    use super::super::fake_tests::{LEASE, Rig, THREAD, WINDOW, by_ref, preview_of, work};

    struct Provider(Mutex<Rig>);

    impl Gate for Provider {
        fn call(&self, request: &Value) -> Value { self.0.locked().call(request) }
        fn name(&self, window: u32) -> Option<Named> { self.0.locked().adapter.named(window) }
        fn now(&self) -> u64 { self.0.locked().fake().now }
    }

    #[test]
    fn a_press_uses_the_single_previewed_transition_even_when_invoke_is_available() {
        let door = Door::new(Provider(Mutex::new(Rig::new())));
        let picked = door.pick(WINDOW as u32).unwrap();
        door.arm(THREAD, LEASE, &picked, true, 60).unwrap();
        for state in [Expansion::Collapsed, Expansion::Expanded] {
            {
                let mut rig = door.gate.0.locked();
                let item = rig.fake().element_mut(2);
                item.role = "ComboBox".into();
                item.patterns.expand = true;
                item.patterns.expansion = Some(state);
            }
            let preview = door.call(&preview_of(LEASE));
            let (generation, frame) = Rig::tokens(&preview);
            let request = work("act", &generation, &frame, by_ref(2), json!("press"));
            let reply = door.call(&request);
            assert!(is_ok(&reply), "{reply}");
            assert_eq!(reply["evidence"]["acted"]["action"], "press");
            assert!(!is_ok(&door.call(&request)));
        }
        assert_eq!(door.gate.0.locked().fake().done, [(WINDOW, vec![42, 2], Do::Expand), (WINDOW, vec![42, 2], Do::Collapse)]);
    }
}
