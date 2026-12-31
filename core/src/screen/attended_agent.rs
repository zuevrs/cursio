//! The agent's side of attended actions: what the agent of the selected Thread may ask of a window that a person has given it, and what it is told back.
//!
//! Boundary v1 is one JSON object in and one out (`handle`). The keys of a request are `v` (1), `op` (`preview`, `show`, `act`, `pause`, `stop`, `resume`,
//! `replay`), `thread`, `lease`, `window`, `generation` and `frame` (all opaque words), `selector`, `action` and `scope` (`window` or `display`), and `image`
//! for a picture of a frame whose tree the agent has; an answer is `ok`, `reason` and, where there is one, a `tree` or an `evidence`. Who may ask is not said
//! by the agent. The host that holds the Thread binds it first (`bind`: its agent, what that agent said at its start, and whether a person is at it), and the
//! host puts the keys that name the Thread, the lease, the window and the generation into the request itself (`mcp::compose`): an agent that tries to say them,
//! or to say that it was allowed, is refused.
//!
//! The rules, each of them held by a test:
//! - Until a core is connected every ask is refused. The core is what lends the window: it knows the leases, the person's approval and the platform, and it
//!   answers the same boundary. This adapter keeps none of that to itself, so there is one place that decides whether a window may be touched.
//! - A Thread that was not bound is refused, except that `pause` and `stop`, which only take power away, always go through.
//! - Only a Thread that a person is at may point at an element, act, or go on; a bot looks and prepares.
//! - Looking comes first. The tree that is given is of the window that was leased and of the generation that holds now, and what the agent may act on is what it was
//!   given, in the frame it was given it in. A fresh build is another generation, so a frame of the build before it is refused. Protected values never reach the agent,
//!   and it never types into a protected field.
//! - A request says what an element is and never where it is, and so does a recipe.
//! - The display is for looking at and is never acted on.
//! - A pause or a stop makes the agent look again before it acts.
//! - A picture is asked for after the tree, is cut to a size, is given only a few times for a frame, and is not given of what is protected.
//! - A picture is given to the Thread that asked for it and to nobody else: one that was bound again (its agent was switched), let go of (it ended), or made to look again
//!   (the window was paused or given back) while the picture was being made is not given and is not counted. What is given is one image part of the result, and never
//!   the text of its pixels or a path (`mcp::result`).
//! - A picture that the core counted as offered and that was not handed over (it was not one that goes on, or its Thread was not the one that asked any more) is said so to the core, with the
//!   reason (`Core::receipt`), so that its screen may be pictured again; one that is handed over is said nothing of, and stays counted.
//! - A step that was carried out is answered with what it came to (`evidence.result`, see `after`): the window changed, did not, is gone, or was not seen after it,
//!   and where it was seen, the element that was worked as it is now and what came and went. It is never answered with a bare yes.

mod after;
pub(super) mod context;
mod progress;
pub mod capabilities;
pub mod visual;
mod counts;
mod images;
pub mod mcp;
mod recipe;
mod reply;
mod request;
pub(super) mod scoped;
#[cfg(test)]
mod tests;

use crate::screen::attended::{Cause, Door, Receipt};
use crate::vendors;
use capabilities::Capabilities;
use counts::Counts;
use recipe::Journal;
use request::{ImageAsk, Kind, Op, Refused, Request, Scope, Selector};
use scoped::{Frames, Hide, Node};
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, RwLock};
use std::time::Instant;

/// What lends the window: the leases, the person's approval and the platform. It answers boundary v1 as `handle` does; what it is asked has been read and bound by the adapter.
pub trait Core: Send + Sync {
    fn ask(&self, request: &Value) -> Value;

    /// What became of a picture that the core counted as offered (`evidence.receipt` is its id), for the Thread that asked for it: it was not handed over, and why, so that the core
    /// may give it back to the yes. The host's word and no agent's: nothing that an agent says reaches it. A core that counts no pictures need not hear it.
    fn receipt(&self, _thread: &str, _id: &str, _said: Receipt) {}
}

/// The door of the controller as the adapter's core: what the adapter asks goes through it, and so does the word on a picture that it offered.
pub struct Through(pub(crate) Arc<Door>);

impl Core for Through {
    fn ask(&self, request: &Value) -> Value {
        self.0.ask(request)
    }

    fn receipt(&self, thread: &str, id: &str, said: Receipt) {
        let _ = self.0.receipt(thread, id, said);
    }
}

impl<F> Core for F
where
    F: Fn(&Value) -> Value + Send + Sync,
{
    fn ask(&self, request: &Value) -> Value {
        self(request)
    }
}

/// Who is at a Thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    /// A Thread that a person began and is at.
    Person,
    /// A run that nobody is at: an Automation, or an agent that another agent started. It may look and prepare, and never point, act or go on.
    Bot,
}

/// What the host told of a Thread when it bound it, and what has been done in it since.
struct Thread {
    caps: Capabilities,
    origin: Origin,
    progress: progress::Steps,
    frames: Frames,
    hints: visual::Hints,
    frame_lease: Option<String>,
    journal: Journal,
    /// Which binding this is: a Thread that is bound again is another, though it has the same word, and what was asked of the one is not for the other.
    recipient: u64,
    /// Refreshed on each action and interruption, even within the same binding.
    ticket: u64,
}

impl Thread {
    // The host can lend the same build and window again. An old selector or
    // picture mask must never cross that handoff, even if the core reuses ids.
    fn frames_for(&self, request: &Request) -> Result<&Frames, Refused> {
        if self.frame_lease.is_some() && self.frame_lease != request.lease {
            return Err(Refused::new("stale", "the lease changed: preview again"));
        }
        Ok(&self.frames)
    }

    fn picture_mask(&self, request: &Request, frame: &str) -> Result<Hide, Refused> {
        self.frames_for(request)?.picture(frame, request.window.as_deref(), request.generation.as_deref(), images::MOST_PER_FRAME)
    }

    fn invalidate(&mut self, bindings: &AtomicU64) {
        self.ticket = bindings.fetch_add(1, Ordering::Relaxed) + 1;
        self.frames.forget();
        self.hints = visual::Hints::default();
        self.frame_lease = None;
    }
}

/// The adapter: the core it asks, the Threads that were bound to it, and its counts.
pub struct Attended {
    core: RwLock<Option<Arc<dyn Core>>>,
    threads: Mutex<HashMap<String, Thread>>,
    counts: Mutex<Counts>,
    /// The tickets that were given, renewed on binding, interruption and completed actions.
    bindings: AtomicU64,
}

impl Attended {
    /// An adapter with no core: it refuses every ask until one is connected.
    pub fn new() -> Attended {
        Attended { core: RwLock::new(None), threads: Mutex::new(HashMap::new()), counts: Mutex::new(Counts::default()), bindings: AtomicU64::new(0) }
    }

    pub fn connect(&self, core: impl Core + 'static) {
        *self.core.write().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(core));
    }

    fn threads(&self) -> MutexGuard<'_, HashMap<String, Thread>> {
        self.threads.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn tally(&self) -> MutexGuard<'_, Counts> {
        self.counts.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What has been asked of this adapter and what it did about it so far.
    pub fn counts(&self) -> Counts {
        self.tally().clone()
    }

    /// Binds a Thread: the agent it runs (the key of its card), the result of that agent's `initialize`, and who is at it. Only the host calls this, and nothing an
    /// agent says reaches it. What the agent can take is returned, and what it lacks is counted. A Thread that is bound again (the agent of a Thread was switched)
    /// starts as new, with nothing looked at and nothing done.
    pub fn bind(&self, thread: &str, agent: &str, initialize: &Value, origin: Origin) -> Result<Capabilities, String> {
        request::opaque("thread", &Value::String(thread.to_string())).map_err(|refused| refused.reason)?;
        let id = vendors::by_key(agent).ok_or_else(|| format!("`{}` is not an agent that Cursio has a card for", request::clean(agent, 40)))?;
        let caps = capabilities::discover(id, initialize)?;
        let ticket = self.bindings.fetch_add(1, Ordering::Relaxed) + 1;
        self.threads().insert(thread.to_string(), Thread { caps: caps.clone(), origin, progress: progress::Steps::default(), frames: Frames::default(), hints: visual::Hints::default(), frame_lease: None, journal: Journal::default(), recipient: ticket, ticket });
        for gap in caps.gaps() {
            self.tally().lacked(gap);
        }
        Ok(caps)
    }

    /// Lets go of a Thread that ended.
    pub fn unbind(&self, thread: &str) {
        self.threads().remove(thread);
    }

    /// What the agent of a bound Thread can take.
    pub fn capabilities(&self, thread: &str) -> Option<Capabilities> {
        self.threads().get(thread).map(|held| held.caps.clone())
    }

    /// How many frames of a Thread the agent could act on now.
    pub fn frames_of(&self, thread: &str) -> usize {
        self.threads().get(thread).map_or(0, |held| held.frames.len())
    }

    /// One request of boundary v1, and its answer.
    pub fn handle(&self, request: &Value) -> Value {
        self.handle_at(request, None)
    }

    fn handle_at(&self, request: &Value, expected: Option<u64>) -> Value {
        let began = Instant::now();
        let (op, answer) = match request::read(request) {
            Ok(read) => {
                let mut answer = self.run(&read, expected);
                if read.op == Op::Act { after::outcome(&mut answer); }
                (read.op.word(), answer)
            }
            Err(refused) => ("unread", reply::refusal(&refused)),
        };
        self.tally().seen(op, &answer, began.elapsed());
        answer
    }

    fn run(&self, request: &Request, expected: Option<u64>) -> Value {
        if request.op.takes_power_away() {
            // The window is given back or paused for any Thread, bound or not; what was looked at is not trusted when the agent goes on.
            self.forget(&request.thread);
            return self.forward(request, None);
        }
        let Some((origin, ticket)) = self.threads().get(&request.thread).map(|held| (held.origin, held.ticket)) else {
            return reply::refusal(&unbound());
        };
        if expected.is_some_and(|seen| seen != ticket) {
            return reply::refusal(&Refused::new("stale", "the Thread changed during the lookup"));
        }
        if request.op.needs_a_person() && origin != Origin::Person {
            return reply::refusal(&Refused::new("bot", "a bot looks and prepares: pointing, acting and going on are for a Thread that a person is at"));
        }
        match request.op {
            Op::Preview => match &request.image {
                Some(ask) => self.picture(request, ask, ticket),
                None => self.look(request, ticket),
            },
            Op::Show | Op::Act => self.point(request, ticket),
            Op::Resume => self.forward(request, None),
            Op::Replay => self.replay(request, ticket),
            Op::Pause | Op::Stop => reply::refusal(&Refused::new("malformed", "pause and stop are not asked of a Thread that is bound")),
        }
    }

    fn forget(&self, thread: &str) {
        if let Some(held) = self.threads().get_mut(thread) {
            held.invalidate(&self.bindings);
        }
    }

    /// What the core says to a request, or that there is no core to ask.
    fn ask_core(&self, request: Map<String, Value>) -> Value {
        let core = self.core.read().unwrap_or_else(PoisonError::into_inner).clone();
        match core {
            Some(core) => core.ask(&Value::Object(request)),
            None => reply::refusal(&Refused::new("unwired", "attended actions are not connected yet")),
        }
    }

    // A monitor interruption can surface first on a preview, a picture or
    // a press. Retire only the binding that made the call, never retry it.
    fn ask_frame(&self, request: &Request, ticket: u64, payload: Map<String, Value>) -> Value {
        let raw = self.ask_core(payload);
        let code = raw.pointer("/evidence/code").and_then(Value::as_str);
        if raw["ok"] == false && matches!(code, Some("stale" | "paused" | "window_gone" | "wrong_window" | "revoked" | "expired")) {
            let mut threads = self.threads();
            if let Some(held) = threads.get_mut(&request.thread).filter(|held| held.ticket == ticket) {
                if request.op == Op::Act && raw.pointer("/evidence/sent") == Some(&Value::Bool(true)) {
                    held.progress.sent(request.lease.as_deref().unwrap_or_default());
                    held.progress.stop();
                }
                held.invalidate(&self.bindings);
            }
        }
        raw
    }

    fn forward(&self, request: &Request, target: Option<&Node>) -> Value {
        reply::from_core(&self.ask_core(to_core(request, target)))
    }

    /// Looks: the core's tree of the window, kept to that window and that generation and with its protected values left out, and remembered by its frame.
    fn look(&self, request: &Request, ticket: u64) -> Value {
        let said = self.ask_frame(request, ticket, to_core(request, None));
        if said["ok"] == true && !after::same_share(&said, request) {
            return reply::refusal(&unbound());
        }
        let mut out = reply::from_core(&said);
        if out.get("ok").and_then(Value::as_bool) != Some(true) {
            return out;
        }
        let Some(raw) = said.get("tree") else {
            return reply::refusal(&Refused::new("bad_tree", "the window gave no tree"));
        };
        let generation = request.generation.as_deref().unwrap_or_default();
        match scoped::scope(raw, request.window.as_deref(), generation, request.scope) {
            Ok((frame, tree)) => {
                {
                    let mut threads = self.threads();
                    let Some(held) = threads.get_mut(&request.thread).filter(|held| held.ticket == ticket) else {
                        return reply::refusal(&unbound());
                    };
                    if held.frame_lease.is_some() && held.frame_lease != request.lease {
                        held.invalidate(&self.bindings);
                    }
                    if held.frame_lease.is_none() {
                        held.frame_lease.clone_from(&request.lease);
                    }
                    held.hints = visual::Hints::default();
                    held.frames.remember(frame);
                }
                self.tally().frames += 1;
                if let Some(map) = out.as_object_mut() {
                    if let Some(id) = tree["frame"].as_str() {
                        map.insert("observation_id".into(), context::observation_id(&request.thread,
                            request.lease.as_deref().unwrap_or_default(), request.window.as_deref().unwrap_or_default(),
                            generation, id).into());
                    }
                    map.insert("tree".into(), tree);
                }
                out
            }
            Err(refused) => reply::refusal(&refused),
        }
    }

    /// A picture of a frame whose tree was handed over, when the agent takes pictures: cut to a size, given only when what is protected in the frame was hidden (and for
    /// a frame of the whole display, only with the backend's word that it was), and counted for the frame once it was given and not before: an ask that comes to no
    /// picture leaves the frame as it was.
    fn picture(&self, request: &Request, ask: &ImageAsk, ticket: u64) -> Value {
        let Some(frame) = request.frame.as_deref() else {
            return reply::refusal(&Refused::new("look_first", "a picture is of a frame whose tree you have: give the frame"));
        };
        let lacks = self.threads().get(&request.thread).map(|held| held.caps.lacks(true)).unwrap_or_default();
        if !lacks.is_empty() {
            for what in lacks.iter().copied() {
                self.tally().lacked(what);
            }
            return reply::missing(&Refused::new("no_images", "the agent of this Thread takes no pictures: the tree says what the window shows"), &lacks);
        }
        let (hide, recipient) = {
            let threads = self.threads();
            let Some(held) = threads.get(&request.thread).filter(|held| held.ticket == ticket) else {
                return reply::refusal(&unbound());
            };
            match held.picture_mask(request, frame) {
                Ok(hide) => (hide, held.recipient),
                Err(refused) => return reply::refusal(&refused),
            }
        };
        let bound = images::Bound::of(ask);
        let mut asked = to_core(request, None);
        asked.insert("image".into(), json!({ "max_side": bound.side, "max_bytes": bound.bytes }));
        if !hide.ids.is_empty() {
            asked.insert("mask".into(), hide.ids.iter().map(|id| Value::from(id.as_str())).collect::<Vec<_>>().into());
        }
        let said = self.ask_frame(request, ticket, asked);
        // Where the core counted a picture as offered it gave the id of it, and every way out of here that does not hand that picture over says so to the core, and why (`Core::receipt`): the
        // picture was never given, and its screen may be pictured again. A picture that is handed over is not said to be taken here: a picture that nobody answers for stays counted.
        let offered = said.pointer("/evidence/receipt").and_then(Value::as_str).map(str::to_string);
        let give_back = |why: Cause| {
            if let Some(id) = &offered {
                self.not_taken(&request.thread, id, why);
            }
        };
        let mut out = reply::from_core(&said);
        if out.get("ok").and_then(Value::as_bool) != Some(true) {
            give_back(Cause::Other);
            return out;
        }
        match images::check(&said, bound, hide.needs_a_word()) {
            Ok(image) => {
                // Only local recognition on this checked picture may publish hints.
                if let Some(fields) = out["evidence"].as_object_mut() {
                    fields.remove("grounding");
                    fields.remove("ocr_hits");
                    fields.remove("ocr_status");
                }
                let mut hints = visual::Hints::default();
                if request.scope == Scope::Window && hide.ids.is_empty() && image["mime"] == "image/png"
                    && self.bound_frame(request, ticket).is_some_and(|f| !f.partial && !f.superseded)
                {
                    self.enrich_ocr(request, frame, ticket, &image, &mut out);
                    let evidence = &mut out["evidence"];
                    let hits = evidence["ocr_hits"].take();
                    let status = match hits.as_array() {
                        Some(lines) if lines.is_empty() => "empty",
                        Some(_) => "ready",
                        None => hits["status"].as_str().unwrap_or_else(|| crate::screen::ocr::unavailable_reason()),
                    };
                    evidence["ocr_status"] = status.into();
                    // Only the merged projection can expose a point. Raw lines
                    // include duplicates and labels of disabled controls.
                    evidence.as_object_mut().unwrap().remove("ocr_hits");
                    hints = visual::Hints::picture(evidence, visual::access(request).map(|(granted, _)| granted));
                }
                // The core took its time, and the Thread may not be the one that asked: nothing goes out to a Thread that was bound again, let go of or made to look again meanwhile.
                if let Err(why) = self.hands_over(request, frame, ticket, recipient, &hide, hints) {
                    give_back(why);
                    return reply::refusal(&stale_recipient());
                }
                if !mcp::is_local() { self.tally().pictures += 1; }
                let cut = images::Bound::cuts(ask);
                if let Some(map) = out.as_object_mut() {
                    let evidence = map.entry("evidence").or_insert_with(|| Value::Object(Map::new()));
                    if let Some(evidence) = evidence.as_object_mut() {
                        evidence.insert("protected_regions".into(), (!hide.ids.is_empty()).into());
                        evidence.insert("mask_id".into(), crate::sha256::hex(json!(hide.ids).to_string().as_bytes()).into());
                        evidence.insert("image".into(), image);
                        evidence.insert("bound".into(), json!({ "side": bound.side, "bytes": bound.bytes, "cut": cut }));
                    }
                }
                out
            }
            Err((refused, why)) => {
                give_back(why);
                reply::refusal(&refused)
            }
        }
    }

    /// The core is told that the picture which it offered under `id` for `thread` was not handed over, and why. A core that is not connected is told nothing.
    fn not_taken(&self, thread: &str, id: &str, why: Cause) {
        let core = self.core.read().unwrap_or_else(PoisonError::into_inner).clone();
        if let Some(core) = core {
            core.receipt(thread, id, Receipt::Refused(why));
        }
    }

    /// Whether the picture of `frame` may go to the Thread that asked for it, and, when it may, counts it for the frame in the same turn of the lock. The Thread has to be the
    /// binding that asked (`recipient`) and still hold the frame, of this window and this generation, with what is to be hidden in it as it was and not pictured more than the few
    /// times. A window that was paused or given back, an agent that was switched or a Thread that ended while the picture was made leaves one of these not so: the reason is that the picture
    /// is for another binding (`Cause::Recipient`) or for a frame that is not the one that is held (`Cause::Stale`).
    fn hands_over(&self, request: &Request, frame: &str, ticket: u64, recipient: u64, hide: &Hide, hints: visual::Hints) -> Result<(), Cause> {
        let mut threads = self.threads();
        let Some(held) = threads.get_mut(&request.thread).filter(|held| held.recipient == recipient) else {
            return Err(Cause::Recipient);
        };
        let same = held.ticket == ticket && held.frames.of(frame, request.window.as_deref(), request.generation.as_deref())
            .is_ok_and(|f| !f.superseded) && held.picture_mask(request, frame).is_ok_and(|now| now == *hide);
        if !same {
            return Err(Cause::Stale);
        }
        if !mcp::is_local() {
            held.frames.pictured(frame);
            held.hints = hints;
        }
        Ok(())
    }

    /// Points at an element, or acts on it: the element must be one that was handed over in the frame that the request names, in this window and this generation,
    /// and an act has more to hold to. An act that was carried out is kept for a recipe.
    fn point(&self, request: &Request, ticket: u64) -> Value {
        if request.op == Op::Act && request.scope == Scope::Display {
            return reply::refusal(&Refused::new("view_only", "the display is for looking at: act on a window"));
        }
        let (Some(frame), Some(selector)) = (request.frame.as_deref(), request.selector.as_ref()) else {
            return reply::refusal(&Refused::new("malformed", "a frame and a selector are needed"));
        };
        let mut refresh = request.op == Op::Act && request.action.as_ref().is_some_and(|a| a.expected_checked.is_some());
        let (node, alike) = match self.resolve(request, frame, selector, ticket) {
            Ok(found) => found,
            Err(refused) if refused.code == "stale" && request.op == Op::Act && selector.index.is_none()
                && selector.name.is_some() && selector.role.is_some()
                && request.action.as_ref().is_some_and(|a| matches!(a.kind, Kind::Press | Kind::Focus | Kind::Scroll)) => {
                // A superseded frame may identify the intended control, never authorize it.
                let Some(old) = self.bound_frame(request, ticket) else { return reply::refusal(&refused) };
                let Ok(node) = old.identify(selector) else { return reply::refusal(&refused) };
                refresh = true;
                (node.clone(), None)
            }
            Err(refused) if request.op == Op::Act && refused.code == "no_match" => {
                let mut answer = reply::refusal(&refused);
                answer["evidence"]["next_step"] = self.missing_target(request, frame, selector, ticket);
                return answer;
            }
            Err(refused) => return reply::refusal(&refused),
        };
        let action = request.action.as_ref().filter(|_| request.op == Op::Act);
        if let Some(action) = action {
            if !node.enabled {
                return reply::refusal(&Refused::new("disabled", "that element is switched off"));
            }
            if action.kind == Kind::PressKey && (!node.focused || !matches!(node.role.as_str(), "AXTextField" | "AXTextArea" | "Edit")) {
                return reply::refusal(&Refused::new("focus", "a key needs the focused edit control"));
            }
            if matches!(action.kind, Kind::SetValue | Kind::PressKey) && node.protected {
                return reply::refusal(&Refused::new("protected", "a password or a secret is typed by the person, never by an agent"));
            }
        }
        // Never hold the thread table across approval. Pause and stop must still get through.
        let gate = {
            let mut threads = self.threads();
            let Some(held) = threads.get_mut(&request.thread).filter(|held| held.ticket == ticket) else {
                return reply::refusal(&unbound());
            };
            if action.is_some() && held.progress.stopped(request.lease.as_deref().unwrap_or_default()) {
                // A refused named lookup must not leave the old share's preview in the way of renewal.
                held.invalidate(&self.bindings);
                return reply::refusal(&Refused::new("unverified", "The previous input may have landed. Preview only. Do not repeat it."));
            }
            held.progress.gate.clone()
        };
        let Ok(_permit) = gate.try_lock() else {
            return reply::refusal(&Refused::new("busy", "wait for the pending step and inspect its outcome before continuing"));
        };
        if !self.threads().get(&request.thread).is_some_and(|held| held.ticket == ticket) {
            return reply::refusal(&unbound());
        }
        // Exactly one fresh lookup before input. Nothing below the dispatch
        // boundary can loop back here, even if a driver loses its reply.
        let mut renewed;
        let (request, node) = if refresh {
            let Some(before) = self.bound_frame(request, ticket) else { return reply::refusal(&unbound()) };
            let look = Request { op: Op::Preview, frame: None, selector: None, action: None,
                image: None, return_observation: false, ..request.clone() };
            let preview = self.look(&look, ticket);
            if preview["ok"] != true { return preview }
            renewed = request.clone();
            renewed.frame = preview["tree"]["frame"].as_str().map(str::to_owned);
            let Some(fresh) = self.bound_frame(&renewed, ticket) else { return reply::refusal(&unbound()) };
            let Some(current) = after::corresponding(&before, &fresh, &node).filter(|n| n.enabled) else {
                let mut answer = reply::refusal(&Refused::new("no_match", "No input sent. The control changed or is ambiguous."));
                answer["tree"] = preview["tree"].clone();
                answer["observation_id"] = preview["observation_id"].clone();
                answer["evidence"]["dispatch"] = "not_sent".into();
                return answer;
            };
            if let Some(expected) = action.and_then(|a| a.expected_checked) {
                let Some(on) = after::checked(current) else {
                    return reply::refusal(&Refused::new("unverified", "No input sent. The switch state is unknown."));
                };
                if on == expected {
                    return json!({"ok":true,"tree":preview["tree"],"evidence":{"sent":false,"next":"check_goal",
                        "result":{"status":"unchanged","effect":"already_set","checked":on,"observation_id":fresh.observation_id(request)}}});
                }
            } else if node.toggle != current.toggle {
                return reply::refusal(&Refused::new("stale", "No input sent. The control state changed."));
            }
            (&renewed, current.clone())
        } else { (request, node) };
        let frame = request.frame.as_deref().unwrap_or_default();
        let raw = self.ask_frame(request, ticket, to_core(request, Some(&node)));
        let mut said = reply::action(&raw, request);
        if let Some(fields) = said["evidence"].as_object_mut() {
            fields.remove("dispatch");
            fields.remove("next_step");
        }
        let unknown_delivery = !raw["ok"].is_boolean() || (raw["ok"] == false && raw["evidence"].get("sent").is_none()
            && matches!(raw["evidence"]["code"].as_str(), Some("lost" | "timeout" | "unconfirmed" | "failed" | "perform_failed")));
        if action.is_some() && unknown_delivery {
            // A malformed or lost reply gives no evidence that input failed.
            if let Some(held) = self.threads().get_mut(&request.thread).filter(|held| held.ticket == ticket) {
                held.progress.uncertain(request.lease.as_deref().unwrap_or_default());
                held.journal.gap();
                held.invalidate(&self.bindings);
            }
            said["evidence"]["dispatch"] = "unknown".into();
            said["evidence"]["completed_steps"] = 0.into();
            said["evidence"]["result"] = json!({"status":"unverified"});
            said["evidence"]["next"] = "stop_unverified".into();
            said["evidence"]["recovery"] = "observe_only_do_not_repeat".into();
            return said;
        }
        if let Some(action) = action && !node.protected && said["evidence"]["code"] == "view_only" {
            // Derive the proposed step from the resolved control. Never echo
            // an explanation, typed value or a selector supplied by the agent.
            let verb = match action.kind {
                Kind::SetValue => "type".to_owned(),
                Kind::PressKey => action.value.clone().unwrap_or_default(),
                Kind::Scroll => format!("scroll_{}", action.value.as_deref().unwrap_or_default()),
                _ => action.kind.word().to_owned(),
            };
            let name = context::label(if node.name.is_empty() { &node.role } else { &node.name });
            said["evidence"]["proposed"] = json!({"action":verb,"label":name});
            said["reason"] = json!("View only. No input was sent. Wait for control approval and preview again before proposing this step.");
        }
        if let Some(action) = action
            && (said["ok"] == true || said.pointer("/evidence/sent") == Some(&Value::Bool(true)))
        {
            let lease = request.lease.as_deref().unwrap_or_default();
            let (before, step, next_ticket) = {
                let mut threads = self.threads();
                // The old action was sent. It must not be replayed or shown as a result of a new binding.
                let Some(held) = threads.get_mut(&request.thread).filter(|held| held.ticket == ticket) else {
                    let mut answer = reply::interrupted(said);
                    answer["evidence"]["dispatch"] = "sent".into();
                    return answer;
                };
                if said["ok"] == true && !matches!(action.kind, Kind::Wait | Kind::PressKey) {
                    held.journal.note(&node, alike, action);
                } else {
                    held.journal.gap();
                }
                let before = held.frames.of(frame, request.window.as_deref(), request.generation.as_deref()).ok().cloned();
                // A preview begun before the action finished cannot authorize the next step.
                held.invalidate(&self.bindings);
                (before, held.progress.sent(lease), held.ticket)
            };
            let mut result = after::of(&raw, request, before.as_ref(), &node, alike);
            if let Some(expected) = action.expected_checked && after::missing_readback(&raw, request, &node) {
                // A missing dispatch receipt never permits another press. A
                // scoped read can still prove that the requested state holds.
                result.dispatch_only = false;
                let look = Request { op: Op::Preview, frame: None, selector: None, action: None,
                    image: None, return_observation: false, ..request.clone() };
                let preview = self.look(&look, next_ticket);
                let mut observed = look;
                observed.frame = preview["tree"]["frame"].as_str().map(str::to_owned);
                if let Some(fresh) = self.bound_frame(&observed, next_ticket)
                    && let Some(old) = &before && fresh.id != old.id
                    && after::corresponding(old, &fresh, &node).and_then(after::checked) == Some(expected)
                {
                    result.result = json!({"status":"changed","effect":"state_observed","checked":expected,
                        "observation_id":fresh.observation_id(request)});
                    result.frame = Some(fresh);
                    if request.return_observation { said["tree"] = preview["tree"].clone(); }
                }
            }
            let mut answer = self.finish_step(request, next_ticket, &gate, step, result, said);
            answer["evidence"]["dispatch"] = "sent".into();
            answer["evidence"]["completed_steps"] = 1.into();
            if let Some(frame) = answer["tree"]["frame"].as_str() {
                let id = context::observation_id(&request.thread, lease, request.window.as_deref().unwrap_or_default(),
                    request.generation.as_deref().unwrap_or_default(), frame);
                answer["next_observation"] = json!({"observation_id":id,"frame":frame});
            } else if answer["evidence"]["next"] == "check_goal" {
                answer["next_observation"] = json!({"tool":"screen_attended","op":"preview"});
            }
            return answer;
        }
        said
    }

    fn missing_target(&self, request: &Request, frame: &str, selector: &Selector, ticket: u64) -> Value {
        let Some(name) = selector.name.as_deref() else { return visual::next_step("stale_frame") };
        // Query the station before taking the adapter lock.
        let access = visual::access(request);
        let threads = self.threads();
        let Some(held) = threads.get(&request.thread).filter(|held| held.ticket == ticket) else {
            return visual::next_step("no_access");
        };
        let Ok(seen) = held.frames_for(request).and_then(|frames|
            frames.of(frame, request.window.as_deref(), request.generation.as_deref())) else {
            return visual::next_step("stale_frame");
        };
        if seen.superseded || seen.partial || selector.index.is_some() || selector.id.is_some() {
            return visual::next_step("stale_frame");
        }
        if seen.nodes.iter().any(|n| n.protected) { return visual::next_step("protected_input") }
        let key = context::label_key(name);
        if scoped::looks_secret(name) || scoped::says_secret(name) { return visual::next_step("protected_input") }
        if key.is_empty() || seen.nodes.iter().any(|n| context::label_key(&n.name) == key
            || n.label.as_ref().is_some_and(|label| context::label_key(label) == key)) {
            return visual::next_step("ambiguous_target");
        }
        if !held.caps.images || held.progress.stopped(request.lease.as_deref().unwrap_or_default()) {
            return visual::next_step("no_access");
        }
        held.hints.missing(frame, name, access)
    }

    fn bound_frame(&self, request: &Request, ticket: u64) -> Option<scoped::Frame> {
        let threads = self.threads();
        let held = threads.get(&request.thread).filter(|held| held.ticket == ticket)?;
        held.frames_for(request).ok()?.of(request.frame.as_deref()?, request.window.as_deref(), request.generation.as_deref()).ok().cloned()
    }

    /// The element of a frame that this Thread was given, which a selector names, and which of its likes it is.
    fn resolve(&self, request: &Request, frame: &str, selector: &Selector, ticket: u64) -> Result<(Node, Option<usize>), Refused> {
        let threads = self.threads();
        let held = threads.get(&request.thread).filter(|held| held.ticket == ticket).ok_or_else(unbound)?;
        let seen = held.frames_for(request)?.of(frame, request.window.as_deref(), request.generation.as_deref())?;
        if request.op == Op::Act && seen.scope == Scope::Display {
            return Err(Refused::new("view_only", "that frame is of the display, which is for looking at: look at the window and act on that"));
        }
        let node = seen.find(selector)?;
        Ok((node.clone(), seen.alike_index(node)))
    }

    /// Makes the recipe of what was done in this Thread. It asks nothing of the window. What was looked at is let go of, for a recipe is run in the window of another
    /// build and after a look at it.
    fn replay(&self, request: &Request, ticket: u64) -> Value {
        let mut threads = self.threads();
        let Some(held) = threads.get_mut(&request.thread).filter(|held| held.ticket == ticket) else {
            return reply::refusal(&unbound());
        };
        if held.journal.is_empty() {
            return reply::refusal(&Refused::new("nothing_done", "nothing was carried out in this Thread yet: there is nothing to make a recipe of"));
        }
        if !held.journal.complete() {
            return reply::refusal(&Refused::new("unverified", "the recording cannot be replayed safely; inspect the window and give the full steps"));
        }
        held.invalidate(&self.bindings);
        let mut evidence = Map::new();
        evidence.insert("recipe".into(), held.journal.recipe());
        reply::answer(true, "the recipe is made and nothing is run: it goes with this share, so keep it; when the person shares the window of the new build, preview it and act step by step", evidence)
    }
}

/// The refusal of a request for a Thread that no agent was bound to.
fn unbound() -> Refused {
    Refused::new("unbound", "no agent is bound to this Thread for attended actions")
}

/// The refusal of a picture that was made for a Thread that is no longer the one that asked for it. The agent is told what to do and nothing of what the picture was.
fn stale_recipient() -> Refused {
    Refused::new(
        "stale_recipient",
        "the Thread that asked for this picture changed while it was made (its agent was switched, the window was paused or given back, or the Thread ended): no picture is given. Look again, then ask again",
    )
}

/// The request as the core is asked it: only what was read and found right, with the element the selector named in place of the selector.
fn to_core(request: &Request, target: Option<&Node>) -> Map<String, Value> {
    let mut map = Map::new();
    map.insert("v".into(), request::VERSION.into());
    map.insert("op".into(), request.op.word().into());
    map.insert("thread".into(), request.thread.clone().into());
    for (key, value) in [("lease", &request.lease), ("window", &request.window), ("generation", &request.generation), ("frame", &request.frame)] {
        if let Some(value) = value {
            map.insert(key.into(), value.clone().into());
        }
    }
    map.insert("scope".into(), request.scope.word().into());
    match (target, &request.selector) {
        (Some(node), _) => {
            map.insert("selector".into(), json!({ "id": node.id, "role": node.role, "name": node.name }));
        }
        (None, Some(selector)) => {
            let mut said = Map::new();
            for (key, value) in [("id", &selector.id), ("role", &selector.role), ("name", &selector.name)] {
                if let Some(value) = value {
                    said.insert(key.into(), value.clone().into());
                }
            }
            if let Some(index) = selector.index {
                said.insert("index".into(), index.into());
            }
            map.insert("selector".into(), Value::Object(said));
        }
        (None, None) => {}
    }
    if let Some(action) = &request.action {
        let mut said = Map::new();
        said.insert("kind".into(), action.kind.word().into());
        // A show points and does nothing, so it carries what would be done and why, and never the text that would be put in.
        if request.op != Op::Show
            && let Some(value) = &action.value
        {
            said.insert("value".into(), value.clone().into());
        }
        if let Some(explain) = &action.explain {
            said.insert("explain".into(), explain.clone().into());
        }
        map.insert("action".into(), Value::Object(said));
    }
    map
}

// ---- the one adapter of the program ------------------------------------------------------------------------------------------------

static ADAPTER: OnceLock<Attended> = OnceLock::new();

fn adapter() -> &'static Attended {
    ADAPTER.get_or_init(Attended::new)
}

/// Boundary v1: one request, one answer. Until a core is connected every request is refused.
pub fn handle(request: &Value) -> Value {
    adapter().handle(request)
}

/// Connects the core. The program connects one, once.
pub fn connect(core: impl Core + 'static) {
    adapter().connect(core);
}

/// Binds a Thread (see `Attended::bind`).
pub fn bind(thread: &str, agent: &str, initialize: &Value, origin: Origin) -> Result<Capabilities, String> {
    adapter().bind(thread, agent, initialize, origin)
}

/// Lets go of a Thread that ended.
pub fn unbind(thread: &str) {
    adapter().unbind(thread);
}

/// What the program's adapter has been asked and what it did about it.
pub fn counts() -> Counts {
    adapter().counts()
}

#[cfg(test)]
#[path = "attended_agent/tests/outcome_tests.rs"]
mod outcome_tests;
