//! The controller: the one place where a request becomes an action, or does not.
//!
//! It holds the lease, asks the backend to find the element, asks the guard whether it may be touched, and only then asks the backend to touch it.
//! An agent's words are claims: the Thread comes from the host, the lease, window, generation and frame are checked against what the host
//! holds, and nothing is believed twice. A request that finds nothing wired, a guard that is not there, an adapter that does not answer as it should,
//! or a lease that is not as it was when the request began, is refused. `stop` and `pause` are the exception that proves it: they only take power
//! away, so they never wait for a request that is in the middle of the window.

mod after;
pub(in crate::screen) mod readback;
mod delegation;
#[cfg(test)]
mod delegation_tests;
mod scope;
pub use scope::SpokenResult;
pub(super) use delegation::Delegation;
pub use delegation::DelegatedTurn;
pub(super) mod replay;
mod signal;
mod spoken;

pub use signal::{DOUBLE_ESC_MS, Signal};
pub use spoken::{Heard, Mic};

use super::approval::{self, APPROVAL_MS, Declined, Fingerprint, Pending, Ticket};
use super::budget::{self, Receipt, Settled, Stats, Used};
use super::lease::{Desk, Ended, Lease, Making, Pause, Seen, Talk};
use super::route::{Event, Intent, Target};
use super::state::{Asking, Lent, State};
use super::{
    Action, Adapter, Asker, Authority, Caller, Code, HOST_KEY, Host, LeaseFacts, Op, Refusal, Request, Response, Scope, forwarded,
};
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq)]
enum WorkSource {
    Live,
    Replay,
    LastReplayStep,
}

fn blocked_risk() -> Refusal {
    Refusal::new(Code::Denied, "Risky actions are blocked.")
}

// A missing risk keyword does not identify what an unfamiliar button,
// icon or shortcut will do. Only positive routine meanings may mutate.
fn routine_step(kind: &str, role: &str, name: &str) -> bool {
    match kind {
        "wait" | "scroll" | "scroll_up" | "scroll_down" | "focus" => true,
        "click" => matches!(role.to_ascii_lowercase().as_str(), "axbutton" | "button" | "axmenuitem" | "menuitem")
            && routine_button(name),
        _ => false,
    }
}

pub(in crate::screen) fn routine_button(name: &str) -> bool {
    crate::screen::attended_host::risk::risk_of("button", name).is_none()
        && matches!(name.trim().to_lowercase().as_str(), "open" | "save" | "cancel" | "back"
            | "открыть" | "сохранить" | "отмена" | "назад" | "вперёд" | "вперед")
}

fn blocked_question(lease: &Lease, pending: &Pending) -> bool {
    let target = &pending.asking.target;
    lease.block_risk && pending.lease == lease.id && (target.secure
        || !routine_step(pending.asking.kind, &target.role, &target.name)
        || crate::screen::attended_host::risk::risk_of(&target.role, &target.name).is_some())
}

#[test]
fn strict_steps_need_a_known_meaning_and_never_approve_a_chord() {
    assert!(routine_step("click", "AXButton", "Open"));
    for label in ["", "➤", "Save and send", "Delete", "Forward", "Erase forever"] {
        assert!(!routine_step("click", "AXButton", label));
    }
    assert!(!routine_step("key", "AXTextField", "Message"));
    assert!(!routine_step("type", "AXTextField", "Message"));
}

#[test]
fn a_blocked_grant_stops_the_whole_replay_before_the_first_click() {
    use super::rig::Rig;
    let rig = Rig::new();
    rig.controller.block_risky_actions();
    let grant = rig.grant("owner", Authority::Do);
    let frame = rig.look("owner", &grant)["frame"].clone();
    rig.needs_approval_for(&["Delete"]);
    assert_eq!(rig.click("owner", &grant, &frame, "Delete")["code"], "denied");
    assert!(rig.question().is_none());
    let step = |name: &str| json!({"selector":{"role":"button","name":name},"action":{"kind":"click"}});
    let replay = json!({"v":1,"op":"replay","lease":grant.lease,"window":grant.window,
        "generation":grant.generation,"recipe":[step("Save"),step("Delete")]});
    assert_eq!(rig.ask(&Rig::agent("owner"), replay)["code"], "denied");
    assert!(rig.fake.clicks().is_empty());
    assert_eq!(rig.click("owner", &grant, &frame, "Save")["ok"], true);
}

/// The longest a lease holds: a yes is for a task, not for a day.
pub const MOST_LEASE_MS: u64 = 30 * 60 * 1000;

/// What the person's yes made, for the Thread to be given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grant {
    pub lease: String,
    pub window: String,
    pub generation: String,
    pub scope: Scope,
    pub authority: Authority,
    pub expires_ms: u64,
}

/// The controller of the one lease of the desktop.
pub struct Controller {
    /// The backend that knows the window: the Mac's, Windows', or a fake. None: nothing is wired and everything is refused.
    adapter: Option<Arc<dyn Adapter>>,
    /// An installed local host must bind a pointer review to the live window.
    #[cfg(target_os = "macos")]
    pub(super) live_window: bool,
    /// The policy. None: nothing is done, only looked at.
    guard: Option<Arc<dyn Adapter>>,
    // The station opens one controller per picker choice. Renewals and
    // changes of authority within that share keep its original restriction.
    block_risk: OnceLock<()>,
    clock: Arc<dyn Fn() -> u64 + Send + Sync>,
    ids: Arc<dyn Fn(&str) -> String + Send + Sync>,
    log: Arc<dyn Fn(&str) + Send + Sync>,
    /// How long to wait after a step that was done before the window is looked at again to tell the agent what it came to. Not set: it is not looked at again.
    wait_after: OnceLock<Duration>,
    /// One request that touches the window at a time. `stop` and `pause` never take it: they change `desk` alone.
    turn: Mutex<()>,
    desk: Mutex<Desk>,
    /// Who is told what happened, and the one that is telling it now.
    listeners: Mutex<Vec<Listener>>,
    delivering: Mutex<()>,
}

type Listener = Arc<dyn Fn(&Event) + Send + Sync>;

/// A yes that is being made, for as long as this is held (`Controller::yes_begins`): what the person says or does in that time is kept for the lease that the yes makes (`Making`), and
/// is let go of when this is dropped, whether the lease was made or the yes came to nothing.
pub(super) struct Beginning<'a> {
    controller: &'a Controller,
}

impl Drop for Beginning<'_> {
    fn drop(&mut self) {
        self.controller.desk.locked().making = None;
    }
}

/// The turn lock serializes actions. Clear this marker on every exit before releasing that lock.
struct Acting<'a>(&'a Controller);

impl Drop for Acting<'_> {
    fn drop(&mut self) {
        self.0.desk.locked().acting = None;
    }
}

/// A spoken press spans two requests. Even a pause followed by a resume between them cancels this press.
pub(super) struct VoicePress<'a> {
    controller: &'a Controller,
    epoch: u64,
}

impl VoicePress<'_> {
    pub(super) fn current(&self) -> bool {
        self.controller.desk.locked().epoch == self.epoch
    }
}

impl Drop for VoicePress<'_> {
    fn drop(&mut self) {
        let mut desk = self.controller.desk.locked();
        if desk.voice_press.is_some_and(|(epoch, _)| epoch == self.epoch) {
            desk.voice_press = None;
        }
    }
}

/// The wall clock in milliseconds: a lease that was given before a night's sleep is over after it, which a clock that stands still in sleep would not say.
fn wall_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_millis() as u64)
}

/// An id that nothing else has: the system's random numbers where it has them. It is no secret (a lease is still checked against the Thread), only one of a kind.
fn random_id(word: &str) -> String {
    use std::hash::{BuildHasher as _, Hasher as _};
    let mut bytes = [0u8; 12];
    if crate::os_fs::random_bytes(&mut bytes).is_none() {
        for (at, part) in bytes.chunks_mut(4).enumerate() {
            let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
            hasher.write_u64(wall_ms());
            hasher.write_usize(at);
            part.copy_from_slice(&(hasher.finish() as u32).to_le_bytes());
        }
    }
    format!("{word}-{}", bytes.iter().map(|byte| format!("{byte:02x}")).collect::<String>())
}

fn not_connected(what: &str) -> Refusal {
    Refusal::new(Code::NotConnected, format!("{what} is not connected: nothing was done"))
}

fn not_open() -> Refusal {
    Refusal::new(Code::WrongThread, "that Thread is not open")
}

/// What an agent is told when it works the window after a press was refused. It says what happened and what to do, and not what else could be pressed: the other buttons of a window are not the
/// agent's to offer in place of the one that the person named.
const PRESS_REFUSED: &str = "a press was refused and nothing was pressed: do not try it again, in another way or on another element; tell the person in the Thread what was refused, and wait for them to ask again";

/// The platform declined, for example because the element was covered, protected or disabled.
/// A stale screen or pending approval is handled separately.
fn declines_a_press(code: Option<Code>) -> bool {
    matches!(code.unwrap_or(Code::Failed), Code::Failed | Code::Protected | Code::Occluded)
}

impl Controller {
    fn build(adapter: Option<Arc<dyn Adapter>>) -> Controller {
        Controller {
            adapter,
            #[cfg(target_os = "macos")]
            live_window: false,
            guard: None,
            block_risk: OnceLock::new(),
            clock: Arc::new(wall_ms),
            ids: Arc::new(random_id),
            log: Arc::new(crate::screen::note),
            wait_after: OnceLock::new(),
            turn: Mutex::new(()),
            desk: Mutex::new(Desk::default()),
            listeners: Mutex::new(Vec::new()),
            delivering: Mutex::new(()),
        }
    }

    /// A controller with nothing behind it: it fails closed, and refuses all but `stop` and `pause`.
    pub fn unwired() -> Controller {
        Controller::build(None)
    }

    /// A controller over a backend. Until a guard is given it only looks.
    pub fn new(adapter: Arc<dyn Adapter>) -> Controller {
        Controller::build(Some(adapter))
    }

    pub fn with_guard(mut self, guard: Arc<dyn Adapter>) -> Controller {
        self.guard = Some(guard);
        self
    }

    pub fn with_clock(mut self, clock: impl Fn() -> u64 + Send + Sync + 'static) -> Controller {
        self.clock = Arc::new(clock);
        self
    }

    pub fn with_ids(mut self, ids: impl Fn(&str) -> String + Send + Sync + 'static) -> Controller {
        self.ids = Arc::new(ids);
        self
    }

    pub fn with_log(mut self, log: impl Fn(&str) + Send + Sync + 'static) -> Controller {
        self.log = Arc::new(log);
        self
    }

    /// A step that was done is followed by a look at the window once `wait` has passed (a window takes a moment to show what a press did), and the answer to the agent says
    /// what the step came to. Without this the answer says that the step was sent and nothing of the window after it. It is said once, when the controller is opened; a second
    /// word is not heard.
    pub fn look_after_steps(&self, wait: Duration) {
        let _ = self.wait_after.set(wait);
    }

    fn now(&self) -> u64 {
        (self.clock)()
    }

    /// `listener` is told, in order, what happens to the window from now on: the strip, the highlight and the voice listen here. It is called with no lock of the
    /// controller held, so it may ask the controller anything; a listener that panics is not heard again for that event and breaks nothing.
    pub fn subscribe(&self, listener: impl Fn(&Event) + Send + Sync + 'static) {
        self.listeners.locked().push(Arc::new(listener));
    }

    /// Tells what has happened and has not been told. One caller tells at a time and takes what the others have left, so the order is the order it happened in.
    fn flush(&self) {
        loop {
            {
                let Ok(_telling) = self.delivering.try_lock() else { return };
                let events = {
                    let mut desk = self.desk.locked();
                    // Spoken suggestions can enqueue a question before Act
                    // resolves the target. Never offer a forbidden decision.
                    if let Some(lease) = &desk.lease && let Some(pending) = &desk.slate.pending
                        && blocked_question(lease, pending)
                    {
                        let blocked = pending.id.clone();
                        desk.slate.pending = None;
                        desk.outbox.retain(|e| !matches!(e, Event::Approval { id, .. } if *id == blocked));
                    }
                    std::mem::take(&mut desk.outbox)
                };
                if !events.is_empty() {
                    let listeners = self.listeners.locked().clone();
                    for event in &events {
                        for listener in &listeners {
                            let _ = crate::window_log::catch_quietly(std::panic::AssertUnwindSafe(|| listener(event)));
                        }
                    }
                }
            }
            if self.desk.locked().outbox.is_empty() {
                return;
            }
        }
    }

    // ---- the person's side: trusted, never an agent's words ----------------------------------------------------------------

    /// The host's word that a Thread is open (its agent is there and the person can see it): only an open Thread is lent a window, and only an open Thread is heard.
    pub fn thread_began(&self, thread: &str) -> Result<(), Refusal> {
        if thread.is_empty() || thread.chars().count() > super::MOST_OPAQUE || thread.chars().any(char::is_control) {
            return Err(Refusal::new(Code::BadRequest, "a Thread is named by 1 to 128 characters"));
        }
        self.desk.locked().threads.insert(thread.to_string());
        Ok(())
    }

    /// The host's word that a Thread is over (closed, or its agent is gone): the lease that was for it ends with it, what it had begun is not carried out,
    /// and the backend is told to drop what it has queued. The same call again is nothing.
    pub fn thread_ended(&self, thread: &str) {
        let ended = self.desk.locked().close(thread);
        if ended.is_some() {
            self.tell_adapter("stop", &Asker::new(thread, Caller::Person));
        }
        self.flush();
    }

    /// Whether the host said the Thread is open and has not said it is over.
    pub fn is_open(&self, thread: &str) -> bool {
        self.desk.locked().threads.contains(thread)
    }

    /// What the Thread's strip shows now: the window it holds and whether that is held back, how its last lease ended, and what the person is asked. What the agent
    /// did last is for the events to say (`State::apply`); a view that was built late starts here and goes on with the events.
    pub fn state(&self, thread: &str) -> State {
        let mut state = State::new(thread);
        {
            let mut desk = self.desk.locked();
            desk.expire(self.now());
            match desk.lease.as_ref().filter(|lease| lease.thread == thread) {
                Some(lease) => {
                    state.lent = Some(Lent {
                        app: lease.app.clone(),
                        scope: lease.scope,
                        authority: lease.authority,
                        expires_ms: lease.expires_ms,
                        held: lease.pause,
                    });
                    state.review = desk.slate.pending.as_ref().map(|pending| pending.review.clone());
                    state.asking = desk.slate.pending.as_ref().map(|pending| pending.asking.clone());
                }
                None if desk.lease.is_none() => {
                    state.ended = desk.last_end.as_ref().filter(|(_, _, owner)| owner == thread).map(|(_, why, _)| *why);
                }
                None => {}
            }
        }
        self.flush();
        state
    }

    /// What the Thread has asked of the window and been given since it opened: counts only.
    pub fn stats(&self, thread: &str) -> Stats {
        self.desk.locked().stats.get(thread).copied().unwrap_or_default()
    }

    /// The word of the one a picture was offered to (the agent's adapter, or the client behind it) on what became of it, under the id the offer came with
    /// (`evidence.receipt`). A picture that was `Taken` stays counted. One that was `Refused` was never given: it is given back to the yes and to the Thread's count,
    /// and its screen may be pictured again, up to `MOST_IMAGE_RETRIES` times for a yes. Whether the word was news: the first word on a picture is the only one, and
    /// the word of another Thread, for a lease that is over, for an id that was never offered or has a word already, is nothing. What is not told is counted as given.
    ///
    /// It is the host's side alone and no op of the boundary, so nothing an agent sends can give a picture back. Like `stop` it never waits for a request that is in
    /// the middle of the window: it changes `desk` alone.
    pub fn receipt(&self, thread: &str, id: &str, said: Receipt) -> bool {
        let settled = {
            let mut guard = self.desk.locked();
            let desk = &mut *guard;
            let Some(live) = desk.lease.as_mut().filter(|live| live.thread == thread) else { return false };
            let settled = live.used.settle(id, said);
            if settled == Some(Settled::GivenBack) {
                let counts = desk.stats.entry(thread.to_string()).or_default();
                counts.images = counts.images.saturating_sub(1);
                counts.images_given_back += 1;
            }
            settled
        };
        let Some(settled) = settled else { return false };
        if let Receipt::Refused(cause) = said {
            let after = if settled == Settled::GivenBack { "given back" } else { "still counted" };
            (self.log)(&format!("attended: a picture was not taken ({}): {after}", cause.word()));
        }
        true
    }

    /// A yes for `thread` is about to pick its window, and the lease for it is not made yet. Until the guard that this gives is dropped, what the person says to the Thread or presses
    /// (the Pause of the strip) is kept for the lease that this yes makes, which begins held back, and a stop of theirs ends the yes so that no lease is made. A lease that stands is
    /// held back or taken away by the same words as ever; this is for the moments in which none does (after a take-back), or in which the one that did is not the one that is made.
    pub(super) fn yes_begins(&self, thread: &str) -> Beginning<'_> {
        let mut desk = self.desk.locked();
        desk.new_target(thread);
        desk.making = Some(Making { thread: thread.to_string(), held: false, stopped: false });
        Beginning { controller: self }
    }

    pub(in crate::screen) fn revoke_control(&self, thread: &str, id: &str) {
        {
            let mut desk = self.desk.locked();
            if !desk.lease.as_ref().is_some_and(|l| l.thread == thread && l.id == id) { return }
            desk.end(Ended::WindowGone);
        }
        self.tell_adapter("stop", &Asker::new(thread, Caller::Person));
        self.flush();
    }

    pub(in crate::screen) fn block_risky_actions(&self) {
        let _ = self.block_risk.set(());
    }

    pub(in crate::screen) fn blocks_risk(&self, thread: &str, id: &str) -> Option<bool> {
        self.desk.locked().lease.as_ref().filter(|l| l.thread == thread && l.id == id).map(|l| l.block_risk)
    }

    /// The person's yes: `thread` may look at (and, with `Authority::Do`, work) `window` for `ttl_ms`. The backend is asked about the window first and nothing
    /// is promised for one it does not know, one of Cursio's own, or a desktop that is already some Thread's.
    pub fn grant(&self, thread: &str, window: &str, scope: Scope, authority: Authority, ttl_ms: u64) -> Result<Grant, Refusal> {
        let granted = self.lend(thread, window, scope, authority, ttl_ms);
        self.flush();
        granted
    }

    fn lend(&self, thread: &str, window: &str, scope: Scope, authority: Authority, ttl_ms: u64) -> Result<Grant, Refusal> {
        let adapter = self.adapter.clone().ok_or_else(|| not_connected("the window backend"))?;
        if thread.is_empty() {
            return Err(Refusal::new(Code::NoLease, "a lease is for a Thread"));
        }
        let _turn = self.turn.locked();
        let now = self.now();
        {
            let mut desk = self.desk.locked();
            desk.expire(now);
            if !desk.threads.contains(thread) {
                return Err(not_open());
            }
            if let Some(held) = &desk.lease
                && held.thread != thread
            {
                return Err(Refusal::new(Code::Busy, "another Thread is using the screen: stop it first"));
            }
        }
        let host = Host { thread: thread.to_string(), caller: Caller::Person, now_ms: now, lease: None, target: None };
        let probe = Request { window: Some(window.to_string()), scope, ..Request::of(Op::Preview) };
        let seen = self.ask(&adapter, &forwarded(&probe, &host));
        if !seen.ok {
            return Err(Refusal::new(seen.code.unwrap_or(Code::Failed), seen.reason));
        }
        let facts = seen.evidence.as_ref().and_then(|evidence| evidence.get("window"));
        let app = facts.and_then(|facts| facts.get("app")).and_then(Value::as_str).unwrap_or_default();
        let bundle = facts.and_then(|facts| facts.get("bundle")).and_then(Value::as_str);
        let pid = facts.and_then(|facts| facts.get("pid")).and_then(Value::as_i64).unwrap_or(0);
        if app.is_empty() {
            return Err(Refusal::new(Code::Failed, "the backend did not say which app the window is of"));
        }
        if crate::screen::is_cursio_name_or_bundle(app, bundle) || (pid > 0 && pid == i64::from(std::process::id())) {
            return Err(Refusal::new(Code::OwnWindow, crate::screen::OWN_WINDOW_REFUSAL));
        }
        let Some(generation) = seen.generation.clone() else {
            return Err(Refusal::new(Code::Failed, "the backend did not say which window it is"));
        };
        let window = seen.window.clone().unwrap_or_else(|| window.to_string());
        let ttl = ttl_ms.clamp(1, MOST_LEASE_MS);
        let lease = Lease {
            id: (self.ids)("lease"),
            thread: thread.to_string(),
            window,
            scope,
            authority,
            block_risk: self.block_risk.get().is_some(),
            generation,
            frame: None,
            app: app.to_string(),
            bundle: bundle.map(str::to_owned),
            replaying: None,
            replay_from: 0,
            replay_screen: None,
            granted_ms: now,
            expires_ms: now.saturating_add(ttl),
            pause: None,
            held_ms: 0,
            went_on_ms: None,
            used: Used::default(),
            seen: None,
            press_refused: None,
        };
        let grant = Grant {
            lease: lease.id.clone(),
            window: lease.window.clone(),
            generation: lease.generation.clone(),
            scope,
            authority,
            expires_ms: lease.expires_ms,
        };
        let mut desk = self.desk.locked();
        // What the person did since the window was picked is met here, in the one place where it is told from what comes after: a stop is the end of this yes, and no lease is made.
        let making = desk.making.clone().filter(|making| making.thread == thread);
        if making.as_ref().is_some_and(|making| making.stopped) {
            return Err(Refusal::new(Code::Revoked, "you stopped it while the window was being lent: choose it again"));
        }
        // Opening the picker already marked the boundary. Keep any words spoken after that.
        if making.is_none() {
            desk.new_target(thread);
        }
        // The same Thread given another window: the first lease is over, so that there is never a second.
        desk.end(Ended::Replaced);
        (self.log)(&format!("attended: {} of a {} of {app} given for {} s", authority.word(), scope.word(), ttl / 1000));
        desk.outbox.push(Event::Lent { thread: thread.to_string(), app: app.to_string(), scope, authority, expires_ms: grant.expires_ms });
        desk.lease = Some(lease);
        desk.epoch += 1;
        // A lease was made: the words that were said to a yes before it are old, and an abandoned yes (no lease made) leaves the count as it was.
        desk.yes += 1;
        // The person spoke to the Thread, or pressed Pause, while the yes was being made: the lease begins held back, as the person's own pause, and only their go on lets it work. Nothing that
        // was given to the lease before goes with it, and nothing new is given.
        if making.is_some_and(|making| making.held) {
            // The hold is as old as the lease: whatever was said before it is older than it, and no go on.
            desk.hold(Pause::Person, self.now());
            (self.log)("attended: held back from the start (the person spoke or paused while the yes was being made)");
        }
        Ok(grant)
    }

    /// Count a direct press as work even when the Thread reports that its agent is idle.
    pub(super) fn begin_voice_press(&self, thread: &str, id: &str) -> Option<VoicePress<'_>> {
        let mut desk = self.desk.locked();
        let lease = desk.lease.as_ref()?;
        if lease.thread != thread || lease.id != id || lease.pause.is_some() || desk.voice_press.is_some_and(|(epoch, _)| epoch == desk.epoch) {
            return None;
        }
        if let Some(plan) = desk.delegated.get_mut(thread) {
            plan.refuse();
        }
        desk.voice_press = Some((desk.epoch, std::thread::current().id()));
        Some(VoicePress { controller: self, epoch: desk.epoch })
    }

    /// The lease, as the person sees it: none when nothing is lent.
    pub fn lease_of(&self, thread: &str) -> Option<String> {
        let held = {
            let mut desk = self.desk.locked();
            desk.expire(self.now());
            desk.lease.as_ref().filter(|lease| lease.thread == thread).map(|lease| lease.id.clone())
        };
        self.flush();
        held
    }

    /// What the lease of `thread` says of itself, as an adapter is told of it: none where the Thread holds no lease. The host puts these into what it asks an agent's
    /// adapter for, so that the agent never says them.
    pub fn lease_facts(&self, thread: &str) -> Option<LeaseFacts> {
        let now = self.now();
        let facts = {
            let mut desk = self.desk.locked();
            desk.expire(now);
            desk.lease.as_ref().filter(|lease| lease.thread == thread).map(|lease| lease.facts(now))
        };
        self.flush();
        facts
    }

    /// Whether the screen is another Thread's: a lease of a Thread that is not `thread` is in force. The host asks before it binds a window for a Thread, so that
    /// the window another Thread is working is never disturbed by a yes that the controller would refuse.
    pub fn lent_to_another(&self, thread: &str) -> bool {
        let busy = {
            let mut desk = self.desk.locked();
            desk.expire(self.now());
            desk.lease.as_ref().is_some_and(|lease| lease.thread != thread)
        };
        self.flush();
        busy
    }

    // ---- the agent's side: untrusted words, with the host beside them ------------------------------------------------------

    /// One request, as JSON in and JSON out, from `asker`: the Thread the host authenticated and the kind of caller. Nothing in `request` is believed.
    pub fn handle(&self, asker: &Asker, request: &Value) -> Value {
        let reply = match Request::parse(request) {
            Ok(request) => self.run(asker, &request),
            Err(refusal) => refusal.into(),
        };
        self.flush();
        reply.to_value()
    }

    fn run(&self, asker: &Asker, request: &Request) -> Response {
        let app = self.desk.locked().lease.as_ref().map(|lease| lease.app.clone()).unwrap_or_default();
        let reply = match request.op {
            // The person works a window with their own hands; to do it for them is the agent's, under a lease and with every check an agent's act has.
            Op::Act | Op::Replay if asker.caller == Caller::Person => {
                Refusal::new(Code::Denied, "the person works a window with their own hands: an act and a replay are the agent's").into()
            }
            Op::Stop => self.stop_by(asker, request),
            Op::Pause => self.pause_by(asker, request),
            Op::Resume => self.resume_by(asker, request),
            Op::Preview | Op::Show | Op::Act => self.worked(asker, request),
            Op::Replay => self.replay_by(asker, request),
        };
        let what = match &request.action {
            Some(action) => format!("{} {}", request.op.word(), action.kind()),
            None => request.op.word().to_string(),
        };
        let outcome = if reply.ok { "done".to_string() } else { format!("refused ({})", reply.code.unwrap_or(Code::Failed).word()) };
        (self.log)(&format!("attended: {} {what} in {}: {outcome}", asker.caller.word(), if app.is_empty() { "no window" } else { &app }));
        reply
    }

    /// Asks an adapter, and takes what it says the careful way: a panic of the adapter is a no.
    fn ask(&self, adapter: &Arc<dyn Adapter>, request: &Value) -> Response {
        match crate::window_log::catch_quietly(std::panic::AssertUnwindSafe(|| adapter.handle(request))) {
            Ok(reply) => Response::of(&reply),
            Err(_) => Response::no(Code::Failed, "the adapter failed: nothing was done"),
        }
    }

    /// Whether `asker` may touch the lease: the person may whichever Thread it is, an agent only its own.
    fn owns(asker: &Asker, lease: &Lease) -> bool {
        asker.caller == Caller::Person || lease.thread == asker.thread
    }

    fn stop_by(&self, asker: &Asker, request: &Request) -> Response {
        let ended = {
            let mut desk = self.desk.locked();
            desk.expire(self.now());
            if desk.lease.is_none() && asker.caller == Caller::Person {
                // Nothing stands to be stopped, but a yes that is being made is what the person stopped: no lease is made for it.
                desk.stop_the_making(None);
            }
            let Some(lease) = &desk.lease else { return Response::yes("nothing was lent") };
            if !Controller::owns(asker, lease) {
                return Refusal::new(Code::WrongThread, "the lease is another Thread's").into();
            }
            if request.lease.as_ref().is_some_and(|claimed| *claimed != lease.id) {
                return Refusal::new(Code::WrongLease, "that is not the lease the host holds").into();
            }
            if asker.caller == Caller::Person {
                desk.stop_the_making(None);
            }
            desk.end(if asker.caller == Caller::Person { Ended::Stopped } else { Ended::Agent })
        };
        if ended.is_some() {
            self.tell_adapter("stop", asker);
        }
        Response::yes("stopped")
    }

    fn pause_by(&self, asker: &Asker, request: &Request) -> Response {
        let now = self.now();
        let held = {
            let mut desk = self.desk.locked();
            desk.expire(now);
            if asker.caller == Caller::Person {
                // The person's Pause, said while a yes for the Thread is being made: it is the lease that the yes makes that begins held back, whether or not one stands now.
                desk.hold_the_making(&asker.thread);
            }
            let Some(lease) = &desk.lease else { return Response::yes("nothing was lent") };
            if !Controller::owns(asker, lease) {
                return Refusal::new(Code::WrongThread, "the lease is another Thread's").into();
            }
            if request.lease.as_ref().is_some_and(|claimed| *claimed != lease.id) {
                return Refusal::new(Code::WrongLease, "that is not the lease the host holds").into();
            }
            desk.hold(if asker.caller == Caller::Person { Pause::Person } else { Pause::Agent }, now)
        };
        if held {
            self.tell_adapter("pause", asker);
        }
        Response::yes("held back")
    }

    /// Lets the backend drop what it has queued: told after the lease has changed, and not waited for in any way that could keep the change back.
    fn tell_adapter(&self, op: &str, asker: &Asker) {
        let Some(adapter) = self.adapter.clone() else { return };
        let host = Host { thread: asker.thread.clone(), caller: asker.caller, now_ms: self.now(), lease: None, target: None };
        let request = json!({ "v": 1, "op": op, "host": host.to_value() });
        let _ = self.ask(&adapter, &request);
    }

    /// The person lets a held lease go on: the window is looked at again first (it must be the one that was lent), the agent has to look again before it
    /// does anything, and the backend is told. Nobody else can: an agent that holds itself back stays held back until a person says so.
    fn resume_by(&self, asker: &Asker, request: &Request) -> Response {
        if asker.caller != Caller::Person {
            return Refusal::new(Code::NeedsPerson, "only the person lets a held lease go on").into();
        }
        let Some(adapter) = self.adapter.clone() else { return not_connected("the window backend").into() };
        let _turn = self.turn.locked();
        let now = self.now();
        let (lease, epoch) = {
            let mut desk = self.desk.locked();
            desk.expire(now);
            let Some(lease) = desk.lease.clone() else {
                return match desk.ended_for(request.lease.as_deref()) {
                    Some(ended) => ended.refusal().into(),
                    None => Refusal::new(Code::NoLease, "nothing is lent").into(),
                };
            };
            if request.lease.as_ref().is_some_and(|claimed| *claimed != lease.id) {
                return Refusal::new(Code::WrongLease, "that is not the lease the host holds").into();
            }
            if lease.pause.is_none() {
                return Response::yes("it was not held back");
            }
            // The window check is active work too. Microphone onset must see it even on an idle Thread.
            desk.acting = Some(desk.epoch);
            (lease, desk.epoch)
        };
        let _checking = Acting(self);
        let host = Host { thread: lease.thread.clone(), caller: Caller::Person, now_ms: now, lease: Some(lease.facts(now)), target: None };
        let ask = Request {
            lease: Some(lease.id.clone()),
            window: Some(lease.window.clone()),
            generation: Some(lease.generation.clone()),
            scope: lease.scope,
            ..Request::of(Op::Resume)
        };
        let seen = self.ask(&adapter, &forwarded(&ask, &host));
        if let Err(refusal) = self.reconcile(&lease, &seen, false) {
            return refusal.into();
        }
        if !seen.ok {
            return Refusal::new(seen.code.unwrap_or(Code::Failed), seen.reason).into();
        }
        // The platform may answer after the grant ran out. Do not publish a resume
        // or leave the platform accepting work on an expired grant.
        let checked_at = self.now();
        let mut guard = self.desk.locked();
        if checked_at >= lease.expires_ms || checked_at < lease.granted_ms {
            guard.expire(checked_at);
            drop(guard);
            self.tell_adapter("stop", asker);
            return Ended::Expired.refusal().into();
        }
        let desk = &mut *guard;
        match desk.lease.as_mut() {
            Some(live) if live.id == lease.id && desk.epoch == epoch => {
                live.pause = None;
                live.held_ms = 0;
                // The person's go on is newer than the talk that is being said: its rest holds nothing back again (`Controller::talk`).
                live.went_on_ms = Some(now);
                // The screen was the person's meanwhile: what the agent saw is not what is there.
                live.frame = None;
                desk.epoch += 1;
                desk.outbox.push(Event::Resumed { thread: lease.thread.clone() });
                Response::yes("going on: look again before anything is done")
            }
            Some(live) if live.id == lease.id && live.pause.is_some() => {
                // A fresh pause can reach the platform just before it accepts the older resume. Restore the hold on the same lease.
                // Keep the turn until the platform has heard it, but let the platform call back into the desk.
                drop(guard);
                self.tell_adapter("pause", asker);
                Refusal::new(Code::Stale, "the lease changed while this was being done").into()
            }
            _ => Refusal::new(Code::Stale, "the lease changed while this was being done").into(),
        }
    }

    /// The person's yes to the question `approval` that was asked of `thread`: the agent may ask for exactly that thing once more, within a minute.
    pub fn approve(&self, thread: &str, approval: &str) -> Result<(), Refusal> {
        let answered = self.answer(thread, approval, true);
        self.flush();
        answered
    }

    /// The person's no to the question `approval`: it stands, and the agent that asks the same again is told so, until the screen is another one. A no to a question that
    /// was said yes to, and is not yet spent, takes that yes back.
    pub fn decline(&self, thread: &str, approval: &str) -> Result<(), Refusal> {
        let answered = self.answer(thread, approval, false);
        self.flush();
        answered
    }

    fn answer(&self, thread: &str, approval: &str, yes: bool) -> Result<(), Refusal> {
        let now = self.now();
        let mut guard = self.desk.locked();
        let desk = &mut *guard;
        desk.expire(now);
        let Some(lease) = desk.lease.as_ref().filter(|lease| lease.thread == thread) else {
            return Err(Refusal::new(Code::NoLease, "nothing is lent to that Thread"));
        };
        // The person's last word stands: a no to a question that they have said yes to, and that the agent has not yet asked again, takes the yes back.
        if !yes && let Some(ticket) = desk.slate.ticket.take_if(|ticket| ticket.id == approval && ticket.lease == lease.id) {
            desk.slate.declined = Some(Declined { lease: ticket.lease, frame: ticket.frame, fingerprint: ticket.fingerprint });
            desk.outbox.push(Event::Declined { thread: thread.to_string(), id: ticket.id });
            return Ok(());
        }
        let Some(pending) = desk.slate.pending.take_if(|pending| pending.id == approval && pending.lease == lease.id) else {
            return Err(Refusal::new(Code::NotFound, "nobody is waiting for that answer"));
        };
        if yes && blocked_question(lease, &pending) {
            desk.outbox.push(Event::Withdrawn { thread: thread.to_string(), id: pending.id });
            return Err(blocked_risk());
        }
        // The question was asked of one sight of the screen: another one is not what the person said yes or no to.
        if lease.pause.is_some() || lease.frame.as_deref() != Some(pending.frame.as_str()) {
            desk.outbox.push(Event::Withdrawn { thread: thread.to_string(), id: pending.id });
            return Err(Refusal::new(Code::Stale, "the screen is not as it was when this was asked"));
        }
        let id = pending.id.clone();
        if yes {
            let Pending { lease, frame, fingerprint, .. } = pending;
            desk.slate.ticket = Some(Ticket { id: id.clone(), lease, frame, fingerprint, expires_ms: now.saturating_add(APPROVAL_MS) });
            desk.slate.declined = None;
            desk.outbox.push(Event::Approved { thread: thread.to_string(), id });
        } else {
            let Pending { lease, frame, fingerprint, .. } = pending;
            desk.slate.declined = Some(Declined { lease, frame, fingerprint });
            desk.slate.ticket = None;
            desk.outbox.push(Event::Declined { thread: thread.to_string(), id });
        }
        Ok(())
    }

    /// The person's yes for exactly this, if they have given it and it is still good: it is spent now.
    fn take_ticket(&self, lease: &Lease, fingerprint: &Fingerprint, now: u64) -> Option<String> {
        let mut desk = self.desk.locked();
        desk.expire(now);
        let fits = desk.slate.ticket.as_ref().is_some_and(|ticket| {
            ticket.lease == lease.id && ticket.fingerprint == *fingerprint && lease.frame.as_deref() == Some(ticket.frame.as_str())
        });
        if fits { desk.slate.ticket.take().map(|ticket| ticket.id) } else { None }
    }

    /// Asks the person, once, whether the agent may do this one thing; what the agent is told is that it must wait, or that the person has said no.
    fn ask_the_person(
        &self,
        lease: &Lease,
        kind: &'static str,
        request: &Request,
        target: Target,
        why: &str,
        (now, epoch): (u64, u64),
    ) -> Response {
        let (frame, fingerprint) = (lease.frame.clone().unwrap_or_default(), approval::fingerprint(request, &target, why));
        let mut guard = self.desk.locked();
        let desk = &mut *guard;
        desk.expire(now);
        if desk.epoch != epoch {
            return Refusal::new(Code::Stale, "the lease changed while this was being asked").into();
        }
        let same = |lease_id: &str, frame_seen: &str, seen: &Fingerprint| lease_id == lease.id && frame_seen == frame && *seen == fingerprint;
        if desk.slate.declined.as_ref().is_some_and(|no| same(&no.lease, &no.frame, &no.fingerprint)) {
            return Refusal::new(Code::Denied, "the person said no to this: do not ask again unless the screen is another one").into();
        }
        if desk.slate.pending.as_ref().is_some_and(|ask| same(&ask.lease, &ask.frame, &ask.fingerprint)) {
            return Refusal::new(Code::NeedsApproval, "the person is asked already: wait for the yes").into();
        }
        let id = (self.ids)("approval");
        desk.slate.withdraw(&lease.thread, &mut desk.outbox);
        let review = super::Review::new(&target, kind, request.action.as_ref().unwrap_or(&Action::Click));
        let asking = Asking { id, target, kind, why: why.to_string() };
        desk.outbox.push(approval::question(&lease.thread, &asking));
        desk.slate.pending =
            Some(Pending { review, id: asking.id.clone(), lease: lease.id.clone(), frame, fingerprint, expires_ms: now.saturating_add(APPROVAL_MS), asking });
        Refusal::new(Code::NeedsApproval, "the person is asked: wait for the yes, then ask again").into()
    }

    /// The person lets the held lease of `thread` go on (the strip's button, the word): the same as a `resume` that only the person can make.
    pub fn resume(&self, thread: &str) -> Result<(), Refusal> {
        let lease = self.lease_of(thread).ok_or_else(|| Refusal::new(Code::NoLease, "nothing is lent to that Thread"))?;
        let request = Request { lease: Some(lease), ..Request::of(Op::Resume) };
        let reply = self.resume_by(&Asker::new(thread, Caller::Person), &request);
        self.flush();
        if reply.ok { Ok(()) } else { Err(Refusal::new(reply.code.unwrap_or(Code::Failed), reply.reason)) }
    }

    /// The lease, vetted against what the request claims; a copy of it and the epoch it was vetted in.
    fn vet(&self, asker: &Asker, request: &Request, now: u64) -> Result<(Lease, u64, Option<Acting<'_>>), Refusal> {
        let mut desk = self.desk.locked();
        desk.expire(now);
        if let Some(claimed) = &request.thread
            && *claimed != asker.thread
        {
            return Err(Refusal::new(Code::WrongThread, "that is not the Thread this request comes from"));
        }
        if !desk.threads.contains(&asker.thread) {
            return Err(not_open());
        }
        let Some(lease) = desk.lease.clone() else {
            return Err(match desk.ended_for(request.lease.as_deref()) {
                Some(ended) => ended.refusal(),
                None => Refusal::new(Code::NoLease, "the person has not lent a window to this Thread"),
            });
        };
        if lease.thread != asker.thread {
            return Err(if request.lease.as_deref() == Some(lease.id.as_str()) {
                Refusal::new(Code::WrongThread, "the lease is another Thread's")
            } else {
                Refusal::new(Code::Busy, "another Thread is using the screen")
            });
        }
        if request.lease.as_ref().is_some_and(|claimed| *claimed != lease.id) {
            return Err(Refusal::new(Code::WrongLease, "that is not the lease the host holds"));
        }
        if let Some(pause) = lease.pause {
            return Err(Lease::paused_refusal(pause));
        }
        // Before the frame, the window and the policy are looked at, and so before the person is asked about a step: nothing is worked after a press was refused, whichever way it is asked for.
        if lease.block_risk && request.op == Op::Replay {
            // Validate the entire sequence before even its first press. Each
            // resolved step is checked again against the actual window below.
            let steps = request.recipe.as_deref().or_else(|| desk.recipes.get(&lease.thread).map(|r| r.steps.as_slice()));
            if steps.is_some_and(|steps| steps.iter().any(|s| !routine_step(s.action.kind(),
                s.selector.role.as_deref().unwrap_or_default(), s.selector.name.as_deref().unwrap_or_default()))) {
                return Err(blocked_risk());
            }
        }
        if request.op == Op::Act && lease.press_refused.is_some() {
            return Err(Refusal::new(Code::Denied, PRESS_REFUSED));
        }
        if request.window.as_ref().is_some_and(|window| *window != lease.window) {
            return Err(Refusal::new(Code::WrongWindow, "the lease is for another window"));
        }
        if request.scope != lease.scope {
            return Err(Refusal::new(Code::WrongWindow, format!("the lease is for a {}", lease.scope.word())));
        }
        if request.generation.as_ref().is_some_and(|generation| *generation != lease.generation) {
            return Err(Refusal::new(Code::Stale, "that is not the window as it is now: look again"));
        }
        if matches!(request.op, Op::Show | Op::Act) && lease.scope == Scope::Display {
            return Err(Refusal::new(Code::ViewOnly, "a display is looked at, and nothing else is done to it"));
        }
        if request.op == Op::Act && lease.authority != Authority::Do {
            return Err(Refusal::new(Code::ViewOnly, "the person lent this window for looking, not for working"));
        }
        if matches!(request.op, Op::Show | Op::Act) && (lease.frame.is_none() || request.frame != lease.frame) {
            return Err(Refusal::new(Code::Stale, "the screen was seen again since: look again"));
        }
        if request.op == Op::Preview {
            // A picture is for the screen the agent has read the tree of: the one the host gave out last.
            if request.image && (lease.frame.is_none() || request.frame != lease.frame) {
                return Err(Refusal::new(Code::Stale, "a picture is of the screen that was seen last: look first"));
            }
            let epoch = desk.epoch;
            if let Some(live) = desk.lease.as_mut() {
                // A picture that is not to be given is refused before it takes a look of the minute, and a look that is refused is not a picture given.
                if let (true, Some(frame)) = (request.image, request.frame.as_deref()) {
                    live.used.may_picture(frame)?;
                }
                live.used.look(now)?;
            }
            return Ok((lease, epoch, None));
        }
        // Register under the same lock as the lease check, before either adapter can run.
        let acting = (request.op == Op::Act).then(|| {
            desk.acting = Some(desk.epoch);
            Acting(self)
        });
        Ok((lease, desk.epoch, acting))
    }

    /// Whether the lease is still what it was when the request was vetted, right before something is done.
    fn still(&self, epoch: u64) -> Result<(), Refusal> {
        let desk = self.desk.locked();
        match &desk.lease {
            None => Err(Refusal::new(Code::Revoked, "the lease ended while this was being done")),
            Some(lease) => match lease.pause {
                Some(pause) => Err(Lease::paused_refusal(pause)),
                None if desk.epoch != epoch => Err(Refusal::new(Code::Stale, "the lease changed while this was being done")),
                None => Ok(()),
            },
        }
    }

    /// Takes what the backend said of the window into the lease: a window that is gone, or is another one now, ends it; a new frame is kept to be given back.
    fn reconcile(&self, lease: &Lease, reply: &Response, keep_frame: bool) -> Result<(), Refusal> {
        let mut guard = self.desk.locked();
        let desk = &mut *guard;
        let Some(live) = desk.lease.as_mut().filter(|live| live.id == lease.id) else { return Ok(()) };
        let changed = reply.ok && (live.replay_changed_app(reply) || reply.generation.as_ref().is_some_and(|generation| *generation != live.generation));
        if reply.code == Some(Code::WindowGone) || changed {
            desk.end(Ended::WindowGone);
            return Err(Ended::WindowGone.refusal());
        }
        if reply.ok && keep_frame {
            if reply.frame.is_some() && live.frame != reply.frame {
                desk.stats.entry(lease.thread.clone()).or_default().frames += 1;
            }
            live.frame = reply.frame.clone();
            // A question was asked of one sight of the screen. Once the agent has seen another one nobody can say yes to it (the answer would be refused), so the strip is
            // told to take it back now, and an agent that still means the thing asks again of the screen that is there. A yes that is given stays, for a layout that returns.
            if let (Some(frame), Some(ask)) = (live.frame.as_deref(), desk.slate.pending.as_ref())
                && ask.frame != frame
            {
                desk.slate.withdraw(&lease.thread, &mut desk.outbox);
            }
        }
        Ok(())
    }

    /// Only a live action extends the recipe. A replay looks again when it finds the next step.
    fn work(&self, asker: &Asker, request: &Request, source: WorkSource) -> Response {
        let mut step = self.spoken_step(asker, request);
        let _turn = self.turn.locked();
        let reply = self.work_under_turn(asker, request, source, &mut step);
        if reply.ok || reply.code == Some(Code::NeedsApproval) {
            step.keep();
        } else {
            step.retire();
        }
        reply
    }

    fn work_under_turn(&self, asker: &Asker, request: &Request, source: WorkSource, step: &mut scope::SpokenStep<'_>) -> Response {
        let Some(adapter) = self.adapter.clone() else { return not_connected("the window backend").into() };
        if asker.caller == Caller::Bot {
            return Refusal::new(Code::BotPrepares, "a bot prepares and does not look at a window or work one").into();
        }
        let now = self.now();
        let (lease, epoch, _acting) = match self.vet(asker, request, now) {
            Ok(vetted) => vetted,
            Err(refusal) => return refusal.into(),
        };
        if source == WorkSource::Live && request.op == Op::Act && lease.replaying.is_some() {
            return Refusal::new(Code::Busy, "a replay is already working this window").into();
        }
        if source != WorkSource::Live && lease.replaying != Some(epoch) {
            return Refusal::new(Code::Stale, "the lease changed during replay").into();
        }
        let mut host = Host { thread: asker.thread.clone(), caller: asker.caller, now_ms: now, lease: Some(lease.facts(now)), target: None };
        // What the request is for decides what the backend is asked: a look is a look, a point is a point, and only work is work.
        let intent = Intent::of(request);
        if intent == Intent::Look {
            let seen = self.ask(&adapter, &forwarded(&intent.forward(request), &host));
            return match self.reconcile(&lease, &seen, true) {
                Ok(()) => {
                    if request.image && seen.ok && seen.frame != request.frame {
                        // The picture would be of a screen that the tree the agent read is not of.
                        return Refusal::new(Code::Stale, "the screen changed since the tree you read: look again, then ask for the picture").into();
                    }
                    // What is asked of a picture goes with it: the bound the agent named, and, for a whole display, that it says it hid what is protected.
                    let asked = request.image.then_some(budget::Asked { bound: request.image_bound, hidden: lease.scope == Scope::Display });
                    let said = self.told(&lease, seen, asked);
                    // A look with nothing in it to look at is not a look that was done: a screen that tells no tree is looked at by its picture, and when
                    // that did not go on, the agent is told so and is not given a yes that is empty.
                    let pictured = said.evidence.as_ref().is_some_and(|evidence| evidence.get("image").is_some());
                    if said.ok && said.lease.is_some() && said.tree.is_none() && !pictured {
                        return Refusal::new(Code::Failed, "the backend gave neither a tree nor a picture: there is nothing to look at").into();
                    }
                    if said.ok {
                        self.announce(Event::Looked { thread: asker.thread.clone() });
                    }
                    said
                }
                Err(refusal) => refusal.into(),
            };
        }
        // Find the element first: what it is decides what may be done to it.
        let found = self.ask(&adapter, &forwarded(&Intent::Look.forward(request), &host));
        if let Err(refusal) = self.reconcile(&lease, &found, false) {
            return refusal.into();
        }
        if !found.ok {
            return self.told(&lease, found, None);
        }
        if found.generation.as_deref() != Some(lease.generation.as_str()) {
            return Refusal::new(Code::Stale, "that is not the window as it is now: look again").into();
        }
        if found.frame != lease.frame {
            return Refusal::new(Code::Stale, "the screen changed since it was seen: look again").into();
        }
        let Some(facts) = found.evidence.as_ref().and_then(|evidence| evidence.get("target")).cloned() else {
            return Refusal::new(Code::Failed, "the backend did not say what the element is: nothing was done").into();
        };
        let target = Target::of(&facts);
        if lease.block_risk && let Intent::Work(action) = &intent
            && !routine_step(action.kind(), &target.role, &target.name) {
            return blocked_risk().into();
        }
        if let Err(refusal) = step.check(&lease, epoch, request, &facts, source) {
            return refusal.into();
        }
        host.target = Some(facts);
        // The floor under any policy: what is typed or keyed into a field that is not plainly an ordinary one is typed by the person.
        if matches!(&intent, Intent::Work(Action::Type(_) | Action::Key(_))) && target.secure {
            return Refusal::new(Code::Protected, "that field is typed by the person: say so in the Thread and they will").into();
        }
        let Some(guard) = self.guard.clone() else { return not_connected("the policy").into() };
        let mut sent = forwarded(&intent.forward(request), &host);
        // The spoken step checked the exact frame, caller, selector and action above.
        // Spend its one-shot screen decision through the normal guard.
        let reviewed = step.approval.is_some();
        if let Some(id) = &step.approval { sent[HOST_KEY]["approval"] = json!(id); }
        let mut decided = self.ask(&guard, &sent);
        // A provider step can reveal a different set of controls. Keep the
        // policy's refusals and require one reviewed direction even on Allow.
        let mut review = None;
        #[cfg(target_os = "macos")]
        let review_scroll = self.live_window;
        #[cfg(not(target_os = "macos"))]
        let review_scroll = cfg!(all(windows, feature = "windows-automation"));
        if review_scroll && !reviewed && decided.ok && matches!(intent, Intent::Work(Action::Key(_) | Action::Type(_))) {
            decided = Response::no(Code::NeedsApproval, "Review the keyboard action");
        }
        if review_scroll && let Intent::Work(Action::Scroll(lines)) = &intent {
            if target.secure || (cfg!(windows) && target.rect.is_none()) {
                return Refusal::new(Code::Denied, "look again for a visible scroll control").into();
            }
            let step = match *lines {
                -1 => "scroll_up",
                1 => "scroll_down",
                _ => return Refusal::new(Code::BadRequest, "one scroll step at a time").into(),
            };
            review = Some(step);
            if decided.ok && !reviewed {
                decided = Response::no(Code::NeedsApproval, step);
            }
        }
        if !decided.ok && decided.code == Some(Code::NeedsApproval) {
            // The policy wants the person's own yes for this. If they have given it, it is spent now and the policy is told; if not, they are asked.
            // A yes is for the element that the person was shown, so one that cannot be told from another is not put to a yes at all: nothing is done to it.
            if !approval::is_told_apart(&target) {
                return Refusal::new(Code::Denied, "the backend did not say what the element is, so a yes cannot be for it: nothing was done").into();
            }
            let fingerprint = approval::fingerprint(request, &target, &decided.reason);
            match self.take_ticket(&lease, &fingerprint, now) {
                Some(ticket) => {
                    sent[HOST_KEY]["approval"] = json!(ticket);
                    decided = self.ask(&guard, &sent);
                }
                None => {
                    let Intent::Work(action) = &intent else {
                        return Refusal::new(Code::Denied, "the policy does not allow this").into();
                    };
                    return self.ask_the_person(&lease, review.unwrap_or(action.kind()), request, target, &decided.reason, (now, epoch));
                }
            }
        }
        if !decided.ok {
            return Refusal::new(decided.code.unwrap_or(Code::Denied), decided.reason).into();
        }
        if let Err(refusal) = self.still(epoch) {
            return refusal.into();
        }
        // The policy may have waited while the call ended. Spend under the
        // desk lock at dispatch, while the turn still serializes the backend.
        if request.op == Op::Act && let Err(refusal) = step.spend(epoch) {
            return refusal.into();
        }
        // Waiting is shared by both platforms. It never posts input or holds the desk lock.
        let done = if let Intent::Work(Action::Wait(ms)) = &intent {
            let start = std::time::Instant::now();
            let duration = Duration::from_millis(*ms);
            loop {
                self.desk.locked().expire(self.now());
                if let Err(why) = self.still(epoch) { return why.into() }
                let left = duration.saturating_sub(start.elapsed());
                if left.is_zero() { break }
                std::thread::sleep(left.min(Duration::from_millis(25)));
            }
            let mut waited = Response::yes("waited");
            waited.evidence = Some(json!({"verified":true}));
            waited
        } else {
            self.ask(&adapter, &sent)
        };
        if !done.ok && matches!(intent, Intent::Work(Action::Click)) && declines_a_press(done.code) {
            // The platform declined the press and nothing was pressed. It is not tried again, by any way of asking, until the person asks the agent again. This request still holds the turn, so the
            // next one is looked at only after this is written. Nothing is retried here, and the lease is not held back: the agent that is told says so in the Thread.
            self.desk.locked().refuse_presses(&lease.id);
        }
        // The policy let the step through before the platform made it, and only the platform's answer says that it was made: a step that it refused, or dropped because the
        // person took over, is never said to the policy, which then leaves what it noted of the step as it was. The word is given before the lease is looked at again, for a
        // step that went out has gone out whatever became of the lease.
        if done.ok {
            let _ = crate::window_log::catch_quietly(std::panic::AssertUnwindSafe(|| guard.delivered(&asker.thread)));
        }
        match self.reconcile(&lease, &done, matches!(intent, Intent::Work(_))) {
            Ok(()) => {
                if !done.ok && done.code == Some(Code::Occluded) && matches!(intent, Intent::Work(Action::Click)) {
                    step.covered();
                }
                // A step that was done is looked at once more, so that the agent is told what it came to and not only that it was sent. A lease that lapsed while the
                // step was under way leaves nothing to look under, and is told as that: nothing is kept of the step, and no word of success is given for it.
                let after = if source != WorkSource::Replay && done.ok && matches!(intent, Intent::Work(_)) {
                    match self.look_after(&adapter, asker, &lease, request, epoch, &target, done.evidence.as_ref().is_some_and(|e| e["verified"] == true)) {
                        Ok(after) => after,
                        Err(lapsed) => {
                            // Not a success and not a step that was not made either: it went out, and the answer says so for the agent that must not make it twice.
                            let mut said = Response::from(lapsed);
                            said.evidence = Some(json!({ "sent": true }));
                            return said;
                        }
                    }
                } else {
                    None
                };
                if done.ok {
                    if let (WorkSource::Live, Intent::Work(action), Some(selector)) = (source, &intent, &request.selector) {
                        self.keep_step(&lease, selector, &target, action, after.as_ref());
                    }
                    let thread = asker.thread.clone();
                    let came = after.as_ref().map(|after| after.came());
                    if came.is_some_and(|result| result != super::route::Came::Changed)
                        && !matches!(intent, Intent::Work(Action::Wait(_) | Action::Key(_) | Action::Scroll(_) | Action::Type(_))) {
                        step.retire();
                    }
                    self.announce(match intent {
                        Intent::Work(action) => Event::Worked { thread, target, kind: action.kind(), came },
                        Intent::Point | Intent::Look => {
                            let marked = done.evidence.as_ref().and_then(|evidence| evidence.get("target"));
                            Event::Pointed { thread, target: target.marked_by(marked), frame: request.frame.clone() }
                        }
                    });
                }
                let mut said = self.told(&lease, done, None);
                if let Some(after) = after {
                    after.tell(&mut said);
                }
                said
            }
            Err(refusal) => refusal.into(),
        }
    }

    /// What happened, to be told once the request is over.
    fn announce(&self, event: Event) {
        self.desk.locked().outbox.push(event);
    }

    /// The reply of the backend as the agent is given it, with the lease's own words beside it.
    fn told(&self, lease: &Lease, mut reply: Response, asked_picture: Option<budget::Asked>) -> Response {
        if reply.ok {
            // What goes on to the agent is what the budget lets through, and only while the lease is still the one that was asked.
            let shaped = budget::shape(reply.tree.take(), reply.evidence.take(), asked_picture);
            let mut guard = self.desk.locked();
            let desk = &mut *guard;
            if let Some(live) = desk.lease.as_mut().filter(|live| live.id == lease.id) {
                reply.lease = Some(live.id.clone());
                reply.window = Some(live.window.clone());
                reply.generation = Some(live.generation.clone());
                reply.frame = live.frame.clone();
                reply.tree = shaped.tree;
                reply.evidence = shaped.evidence;
                if let (Some(frame), Some(tree)) = (&live.frame, &reply.tree) {
                    live.seen = Some(Seen { frame: frame.clone(), tree: tree.clone() });
                }
                let counts = desk.stats.entry(lease.thread.clone()).or_default();
                counts.trees += u32::from(reply.tree.is_some());
                if shaped.picture {
                    // Counted now, so that a receiver that never says what became of it is a picture given; the id is what it answers with (`receipt`).
                    let receipt = (self.ids)("picture");
                    if let Some(Value::Object(evidence)) = reply.evidence.as_mut() {
                        evidence.insert("receipt".to_string(), Value::String(receipt.clone()));
                    }
                    counts.images += 1;
                    live.used.gave_picture(reply.frame.as_deref(), &receipt);
                }
            }
        } else {
            reply.frame = None;
            reply.tree = None;
            reply.evidence = None;
        }
        reply
    }
}
