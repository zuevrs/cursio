//! What opens window control, and when it closes again: the person's Go, pressed on the strip of the Thread they have in front of them after they chose a window and saw who receives
//! it, and nothing else.
//!
//! Nothing is open by default: no controller stands in the process, no agent is bound to the tool and no Thread is offered it. The Go opens the assembly for that one Thread (the person's
//! consent is made here from that press and from nowhere else), and the assembly closes when the lease of that Thread is over, however it ends: stopped, run out, the Thread closed, the window
//! gone, Escape twice or a change of principal. The next one needs another Go. No setting, no key and no file keeps a yes, and a start of the app begins closed.
//!
//! The Thread that asks is verified against what the window says it has open: a Go for a Thread that is not the selected one, that has no agent running here, that no person began (an
//! Automation's, or one that another agent started), or whose card named another agent than the one that runs in it now (it was switched after the person was asked), is refused and nothing
//! is opened. A call of the tool is answered only while the window still says of its Thread what it said at the Go: a Thread that is another agent, in another pane or no person's any more is
//! not served in the time that the end of its task waits to run.
//! What the window tells the station (`thread_began`, `thread_ended`, `select`) only says what is open and in front; it lends nothing.
//! A window is lent as the person chose it: their press on the list is told to the platform (`Controller::chosen`), which notes who the window is then, and a Go, or the right to work after it, for a
//! window that has that number and is not that one is refused before any lease is made.
//!
//! A whole screen is not lent by the Go. The Go on the card that warns that everything on the screen is shown asks for a picture of it (`Platform::peek_display`, after that warning), made for the
//! person alone, and opens nothing; the card shows it, and the press that follows is the yes, to that picture, for that Thread and for the agent that the card named. It is verified again as the Go
//! is, against the picture that was kept and the Thread as it was, and a picture that is not the one kept, or is of a Thread that changed, is no yes: it is taken back (`withdraw_screen`), as it is
//! when the card is cancelled, the Thread is closed or its agent is switched, and another press ends it.

#[path = "live.rs"]
mod visual_live;
mod context;
pub use context::{active_share_prompt_context, prepare_share_turn};
pub(super) use context::prime_window;
use super::bridge::{Bridge, Face, Runner, Talks};
use super::policy::{GuardPolicy, Sight};
use crate::screen::{Program, attended, attended_agent::mcp, attended_trace::{TraceEventKind, TraceRecorder, TraceState}};
use crate::screen::attended_visual::{plan::{SurfaceAnchor, VisualAction}, session::VisualSession, review::{Token, now_ms}};
use crate::screen::attended_guard::controls as host;
use std::sync::mpsc;
use crate::screen::attended::{AgentPort, Code, Consent, Live, Platform, Standing};
use crate::screen::attended_ui as ui;
use crate::screen::attended_ui::Controller as _;
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, Weak};

/// What the window knows of a Thread that the host cannot: the agent that runs in it (the key of its card), what that agent said when it began, and whether a person is at it.
#[derive(Clone, Debug, PartialEq)]
pub struct ThreadFacts {
    pub agent: String,
    pub initialize: Value,
    pub a_person_is_at_it: bool,
    /// The pane of the session server that the Thread runs in: a call of the tool is followed up through the programs that started it to the program of a pane, and that pane says which
    /// Thread it came from (`relay`).
    pub pane: Option<u32>,
}

#[derive(Default)]
struct Seen {
    // Keep the same allocation across identical frame reports. Closing, changing or reopening a
    // Thread breaks consent even when all its fields later look the same.
    threads: HashMap<String, Arc<ThreadFacts>>,
    selected: Option<String>,
}

/// A replacement lease never inherits consent, even for the same window.
struct Session {
    lease: String,
    visual: VisualSession,
    place: Option<ui::Rect>,
    trace: TraceRecorder,
    window: u32,
    dispatching: Option<Token>,
    // The relay owns capture and its picture receipt. The strip only sends a decision.
    waiting: Option<(Token, mpsc::Sender<()>)>,
    frame: Option<String>,
    can_act: bool,
    block_risk: bool,
    expiring: bool,
    snapshot: Option<context::Snapshot>,
    preview_gate: Arc<Mutex<()>>,
}

impl Session {
    fn record(&mut self, kind: TraceEventKind, status: &str, flags: (bool, bool)) {
        self.trace.record(kind, status, flags.0, flags.1);
    }

    fn invalidate(&mut self) {
        self.snapshot = None;
        self.waiting = None;
        self.visual.invalidate_frame();
        self.frame = None;
    }
}

fn flush_trace(mut trace: TraceRecorder, run: &Runner, flags: (bool, bool)) {
    if trace.state() == TraceState::Off { return; }
    trace.record(TraceEventKind::Stop, "succeeded", flags.0, flags.1);
    run(Box::new(move || {
        if let Err(error) = trace.finish(&crate::config::data_dir()) {
            eprintln!("cursio: screen trace: {}", crate::io_words::why(&error));
        }
    }));
}

type Sessions = Arc<Mutex<Option<Session>>>;

fn follow_lease(live: &Live, window: u32, run: Runner, station: Weak<Station>) -> Sessions {
    let sessions: Sessions = Arc::default();
    let held = sessions.clone();
    let controller = Arc::downgrade(live.controller());
    let reviewer = station.clone();
    // Replacement within one task is either renewal or a change of access.
    // Renewal must respect both an explicit Visual opt-out and Point mode.
    let replacing = Mutex::new(None);
    live.controller().subscribe(move |event: &attended::Event| {
        use attended::Event;
        let tracing = held.locked().as_ref().is_some_and(|s| s.trace.state() != TraceState::Off);
        let flags = if tracing { visual_live::protection(window) } else { (true, true) };
        let old = match event {
            Event::Lent { thread, .. } => {
                let Some(controller) = controller.upgrade() else { return };
                let Some(facts) = controller.lease_facts(thread) else { return };
                let Some(block_risk) = controller.blocks_risk(thread, &facts.id) else { return };
                #[cfg(windows)]
                if facts.scope == attended::Scope::Window && host::options(&facts.id).is_none() {
                    host::bind_windows(&facts.window, &facts.id);
                }
                // The bridge announces a grant without geometry. Seed the
                // strip before the first preview, even for a stationary window.
                let place = (facts.scope == attended::Scope::Window).then(|| {
                    let p = reviewer.upgrade()?.platform.window_place(window)?;
                    Some(ui::Rect::new(p.x, p.y, p.w, p.h))
                }).flatten();
                host::begin_input(&facts.id);
                let mut visual = VisualSession::new(facts.scope, window, facts.generation);
                let mut point = false;
                if let Some(station) = reviewer.upgrade() {
                    station.face.with(&mut |ui| {
                        point = ui.window_grant().is_some_and(|g| g.owner == *thread && g.window == window
                            && g.access == ui::WindowAccess::Point);
                    });
                }
                let work = facts.authority == attended::Authority::Do;
                let opt_in = replacing.locked().take().filter(|(previous, _)| *previous == work)
                    .map_or(point || work, |(_, enabled)| enabled);
                visual.set_opt_in(opt_in);
                let old = held.locked().replace(Session {
                    window, waiting: None, dispatching: None, frame: None, expiring: false, can_act: facts.authority == attended::Authority::Do,
                    lease: facts.id, block_risk, snapshot: None, preview_gate: Arc::default(),
                    place,
                    visual,
                    trace: TraceRecorder::default(),
                });
                if place.is_some() && let Some(station) = reviewer.upgrade() { station.refresh_overlay(); }
                old
            }
            Event::Approval { thread, id, target, .. } => {
                // A spoken proposal waits inside the controller. Answer it on the
                // same turn, even when the floating window has not drawn a frame.
                let Some(controller) = controller.upgrade() else { return };
                let Some(station) = reviewer.upgrade() else { return };
                let Some(lease) = held.locked().as_ref().filter(|s| s.can_act).map(|s| s.lease.clone()) else { return };
                let state = controller.state(thread);
                if state.asking.as_ref().is_none_or(|a| a.id != *id || a.target != *target) { return }
                if host::options(&lease).is_some_and(|(o, _)| o.preview()) {
                    let _ = controller.decline(thread, id);
                    return;
                }
                let risky = target.secure || super::risk::risk_of(&target.role, &target.name).is_some()
                    || state.review.as_ref().is_none_or(|r| r.target != target.name || !host::routine(r));
                if station.automatic(thread, &lease, risky) && controller.approve(thread, id).is_ok() {
                    #[cfg(target_os = "macos")]
                    crate::screen::attended_mac::review::accept_current();
                }
                return;
            }
            Event::Held { why, .. } => {
                if let Some(session) = held.locked().as_mut() {
                    let kind = if *why == attended::Pause::Manual { TraceEventKind::Takeover } else { TraceEventKind::Pause };
                    session.invalidate();
                    session.visual.suspend();
                    session.dispatching = None;
                    session.record(kind, "succeeded", flags);
                }
                return;
            }
            Event::Ended { why, .. } => {
                let old = held.locked().take();
                if let Some(s) = &old {
                    if *why == attended::Ended::Replaced {
                        *replacing.locked() = Some((s.can_act, s.visual.is_opted_in()));
                    }
                    host::end_input(&s.lease);
                }
                old
            }
            Event::Resumed { thread } => {
                if let Some(facts) = controller.upgrade().and_then(|c| c.lease_facts(thread))
                    && let Some(s) = held.locked().as_mut().filter(|s| s.lease == facts.id)
                {
                    host::begin_input(&facts.id);
                    s.invalidate();
                    s.visual.suspend();
                    s.dispatching = None;
                }
                return;
            }
            Event::Looked { .. } | Event::Worked { .. } | Event::Pointed { .. } | Event::Refused { .. } => {
                let mut sessions = held.locked();
                let Some(session) = sessions.as_mut() else { return };
                match event {
                    Event::Looked { .. } => {
                        // A picture of the same tree also emits Looked. The
                        // snapshot is checked against the controller frame.
                        let snapshot = session.snapshot.take();
                        session.invalidate();
                        session.snapshot = snapshot;
                        session.record(TraceEventKind::Preview, "succeeded", flags);
                    }
                    Event::Pointed { .. } => session.record(TraceEventKind::Show, "succeeded", flags),
                    Event::Worked { came, .. } => {
                        session.invalidate();
                        session.record(TraceEventKind::Act, "succeeded", flags);
                        if let Some(outcome) = came {
                            let changed = matches!(outcome, attended::Came::Changed);
                            session.record(TraceEventKind::Verify, if changed { "succeeded" } else { "failed" }, flags);
                        }
                    }
                    Event::Refused { .. } => session.record(TraceEventKind::Refusal, "denied", flags),
                    _ => unreachable!(),
                }
                return;
            }
            _ => return,
        };
        if let Some(mut old) = old {
            old.visual.on_pause_or_stop();
            flush_trace(old.trace, &run, flags);
        }
    });
    let moving = sessions.clone();
    live.on_window_moved(move |_, place| {
        if let Some(session) = moving.locked().as_mut() {
            session.invalidate();
            session.place = Some(ui::Rect::new(place.x, place.y, place.w, place.h));
        }
        if let Some(station) = station.upgrade() { station.refresh_overlay(); }
    });
    sessions
}

/// The one task that is open: the assembly that the Go made, the strip's bridge to it and the Thread it is for.
struct Task {
    sessions: Sessions,
    serial: u64,
    blocks: Arc<AtomicUsize>,
    thread: String,
    live: Arc<Live>,
    bridge: Arc<Bridge>,
    /// What the window said of the Thread when the person pressed Go: its agent, its pane and whether a person is at it. What the person agreed to was that, and no other.
    facts: Arc<ThreadFacts>,
}

/// The picture of a whole screen that the person was shown and has not yet said yes to: whose card it is on, which screen it is of, the word that names it, and what the window said of the Thread
/// when it was shown. The yes is to that picture of that screen in that Thread, and no other.
struct Previewed {
    owner: String,
    display: u32,
    picture: String,
    facts: Arc<ThreadFacts>,
}

pub struct Station {
    me: Weak<Station>,
    platform: Arc<dyn Platform>,
    agent: Arc<dyn AgentPort>,
    face: Arc<dyn Face>,
    run: Runner,
    seen: Mutex<Seen>,
    task: Mutex<Option<Task>>,
    overlay_changed: Mutex<Option<ui::Wake>>,
    /// The picture of a whole screen that was shown and is waiting for the person's yes: one at a time.
    previewed: Mutex<Option<Previewed>>,
    serials: AtomicU64,
    /// Counts the person's stops: a Go that was pressed before the latest stop is not carried out, for the person has taken it back.
    stops: AtomicU64,
    /// The Thread's own dictation, which the microphone of every strip that this station opens asks for a talk (`bridge/mic.rs`).
    talks: Mutex<Option<Arc<dyn Talks>>>,
    /// For each Thread, the lease (the id of its yes) under which the client of its agent last asked for the tool's list and was given the tool (`client_listed`). A lease's id is never made again, so
    /// what is noted of one says nothing of the next.
    listed: Mutex<HashMap<String, String>>,
    /// Whether a press for a command in words is being carried out (`spoken_press`): one at a time, and a second is refused and never queued behind it.
    pressing: AtomicBool,
}

/// What the policy asks of the screen: the Thread that is open in front of the person, and whether the window of the lease is in front too.
// Each queued hold blocks work until it reaches the controller. A stop
// keeps its block for the rest of this task, even if another Go follows.
struct Looking {
    blocks: Arc<AtomicUsize>,
    facts: Arc<ThreadFacts>,
    station: Weak<Station>,
    platform: Arc<dyn Platform>,
}

impl Sight for Looking {
    fn holding(&self) -> bool { self.blocks.load(Ordering::SeqCst) != 0 }

    fn selected(&self) -> Option<String> {
        let station = self.station.upgrade()?;
        let seen = station.seen.locked();
        let thread = seen.selected.as_ref()?;
        let current = seen.threads.get(thread)?;
        (Arc::ptr_eq(current, &self.facts) && self.blocks.load(Ordering::SeqCst) == 0).then(|| thread.clone())
    }

    fn foreground(&self) -> bool {
        // Use the native check for the specific lent window, even within
        // one process. A busy poll leaves the final check to the adapter.
        self.platform.access_lost().is_none()
            && self.platform.window_lost().is_none()
            && self.platform.lent_app_in_front() != Some(false)
            && self.platform.standing() == Standing::Running
    }
}

impl Station {
    /// A station over a platform's adapter and an agent's. It opens nothing, and the strip is not joined to it until `plug` does.
    pub fn new(platform: Arc<dyn Platform>, agent: Arc<dyn AgentPort>, face: Arc<dyn Face>, run: Runner) -> Arc<Station> {
        Arc::new_cyclic(|me| Station {
            me: me.clone(),
            platform,
            agent,
            face,
            run,
            seen: Mutex::new(Seen::default()),
            task: Mutex::new(None),
            overlay_changed: Mutex::new(None),
            previewed: Mutex::new(None),
            serials: AtomicU64::new(0),
            stops: AtomicU64::new(0),
            talks: Mutex::new(None),
            listed: Mutex::new(HashMap::new()),
            pressing: AtomicBool::new(false),
        })
    }

    /// The strip of the app is joined to it: the screen button is offered, and what the person presses reaches the station.
    pub fn plug(self: &Arc<Self>) {
        ui::connect(self.clone());
    }

    /// The window's own dictation is joined to the microphone of the strip: a press of it asks the Thread for a talk. A strip that is open already keeps what it had; until this is called the
    /// microphone asks nothing and stays dark.
    pub fn join_talks(&self, talks: Arc<dyn Talks>) {
        *self.talks.locked() = Some(talks);
    }

    /// Whether a task is open.
    pub fn is_open(&self) -> bool {
        self.task.locked().is_some()
    }

    // ---- what the window says ----------------------------------------------------------------------------------------------

    /// A Thread has an agent running and a person at it, or none. Told again as it is, it is no news; told as another agent, another pane or another word of who is at it, what was lent to
    /// the Thread before is not lent to this one.
    pub fn thread_began(&self, thread: &str, facts: ThreadFacts) {
        let previous = {
            let mut seen = self.seen.locked();
            if seen.threads.get(thread).is_some_and(|known| **known == facts) {
                return;
            }
            seen.threads.insert(thread.to_string(), Arc::new(facts))
        };
        if let Some(previous) = previous {
            self.forget_preview_of(thread);
            self.finish_later(&previous);
        }
    }

    /// A Thread is closed, or its agent was switched: what was lent to it ends, and nothing is lent to it again until its next Go.
    pub fn thread_ended(&self, thread: &str) {
        let previous = self.seen.locked().threads.remove(thread);
        self.forget_preview_of(thread);
        if let Some(previous) = previous {
            self.finish_later(&previous);
        }
    }

    /// The Thread the person has open in front of them, or none. Changing Threads retires control before the queued hold is released.
    pub fn select(&self, thread: Option<&str>) {
        {
            let mut seen = self.seen.locked();
            if seen.selected.as_deref() == thread {
                return;
            }
            seen.selected = thread.map(str::to_string);
        }
        self.queue_hold(thread);
    }

    fn queue_hold(&self, except: Option<&str>) {
        let job = {
            let task = self.task.locked();
            let Some(task) = task.as_ref().filter(|task| except != Some(task.thread.as_str())) else { return };
            task.blocks.fetch_add(1, Ordering::SeqCst);
            host::local_input(true, false);
            if let Some(session) = task.sessions.locked().as_mut() {
                session.invalidate();
                session.visual.suspend();
            }
            let blocks = task.blocks.clone();
            let live = task.live.clone();
            let thread = task.thread.clone();
            move || {
                // Held and Resumed mirror this exact lease into the guard.
                // ThreadChanged means permanent loss of the principal.
                live.hold(&thread);
                blocks.fetch_sub(1, Ordering::SeqCst);
            }
        };
        (self.run)(Box::new(job));
    }

    /// The platform's word of the lease is taken into the controller's: the person's own input, a window that lost the focus, a lease that was revoked. It is called often, and what changes
    /// nothing costs nothing.
    pub fn poll(&self) {
        let current = self.task.locked().as_ref().map(|t| (t.live.clone(), t.sessions.clone(), t.thread.clone()));
        let Some((live, sessions, thread)) = current else { return };
        live.poll();
        if let Some(facts) = live.controller().lease_facts(&thread) {
            self.discard_input(&live, &thread, &facts.id);
            let warning = facts.left_ms <= 60_000 && sessions.locked().as_mut()
                .is_some_and(|s| s.lease == facts.id && s.visual.is_window() && !std::mem::replace(&mut s.expiring, true));
            if warning { self.refresh_overlay(); }
        }
        // The controller announces the grant before arming the window. Read its first
        // position here on the worker, then follow movement notifications.
        let missing = sessions.locked().as_ref().filter(|s| s.visual.is_window() && s.place.is_none()).map(|s| s.lease.clone());
        if let Some(lease) = missing && let Some(place) = live.window_place_of(&thread) {
            let mut held = sessions.locked();
            if let Some(s) = held.as_mut().filter(|s| s.lease == lease && s.place.is_none()) {
                s.place = Some(ui::Rect::new(place.x, place.y, place.w, place.h));
                drop(held);
                self.refresh_overlay();
            }
        }
    }

    /// The Threads that the window has said an agent runs in, each with the pane it runs in: what the relay reads a call's sender from.
    pub fn panes(&self) -> Vec<(String, u32)> {
        self.seen.locked().threads.iter().filter_map(|(thread, facts)| Some((thread.clone(), facts.pane?))).collect()
    }

    fn refresh_overlay(&self) {
        let wake = self.overlay_changed.locked().clone();
        if let Some(wake) = wake { wake(); }
    }

    pub fn on_overlay_change(&self, wake: ui::Wake) {
        *self.overlay_changed.locked() = Some(wake);
    }

    /// Read only the current task's geometry. Poll and preview fill in a
    /// missing first position, and the platform's move callback updates it.
    pub fn strip_place(&self, owner: &str, window: u32) -> Option<ui::Rect> {
        let task = self.task.try_lock().ok()?;
        let task = task.as_ref().filter(|t| t.thread == owner)?;
        let sessions = task.sessions.try_lock().ok()?;
        sessions.as_ref().filter(|s| s.window == window && s.visual.is_window())?.place
    }

    /// Reading the overlay must never wait for a task being closed by the host.
    pub fn overlay<R>(&self, owner: &str, read: impl FnOnce(Option<ui::Rect>, &VisualSession) -> R) -> Option<R> {
        let task = self.task.try_lock().ok()?;
        let task = task.as_ref().filter(|t| t.thread == owner && t.blocks.load(Ordering::SeqCst) == 0)?;
        let sessions = task.sessions.try_lock().ok()?;
        let session = sessions.as_ref()?;
        Some(read(session.place, &session.visual))
    }

    fn with_session<R>(&self, sender: &str, lease: &str, use_it: impl FnOnce(&mut Session) -> R) -> Option<R> {
        let known = {
            let seen = self.seen.locked();
            if seen.selected.as_deref() != Some(sender) { return None; }
            seen.threads.get(sender)?.clone()
        };
        let (live, sessions, blocks) = {
            let task = self.task.locked();
            let task = task.as_ref().filter(|t| t.thread == sender && Arc::ptr_eq(&known, &t.facts))?;
            (task.live.clone(), task.sessions.clone(), task.blocks.clone())
        };
        let facts = live.controller().lease_facts(sender)?;
        if facts.paused || facts.id != lease || self.platform.standing() != Standing::Running { return None; }
        let mut held = sessions.locked();
        let session = held.as_mut().filter(|s| s.lease == lease && blocks.load(Ordering::SeqCst) == 0)?;
        // This is also the lock under which the final visual attempt takes
        // its review. A host approval cannot turn a blocked plan into input.
        if session.block_risk && session.visual.review(now_ms()).is_some_and(|r| !routine_visual(&r.action())) {
            session.invalidate();
            return None;
        }
        Some(use_it(session))
    }

    fn discard_input(&self, live: &Live, thread: &str, lease: &str) {
        let Some(generation) = host::pending_input(lease) else { return };
        live.controller().discard_plan(thread, lease);
        if self.with_session(thread, lease, |s| {
            s.invalidate();
            s.dispatching = None;
        }).is_some() {
            host::discarded(lease, generation);
            self.refresh_overlay();
        }
    }

    pub fn expiring(&self, lease: &str) -> bool {
        self.task.try_lock().ok().and_then(|task| {
            Some(task.as_ref()?.sessions.try_lock().ok()?.as_ref().is_some_and(|s| s.lease == lease && s.expiring))
        }).unwrap_or(false)
    }

    pub fn extend(self: &Arc<Self>, owner: String, lease: String, stamp: (u64, u64)) {
        let station = self.clone();
        (self.run)(Box::new(move || {
            let mut choice = None;
            station.face.with(&mut |ui| {
                if ui.is_of(&owner) && ui.control_stamp() == stamp && ui.strip_up()
                    && let Some(live) = ui.live().filter(|l| l.asking.is_none() && l.paused.is_none())
                    && let ui::Scope::Window { id, app, .. } = &live.scope {
                    choice = Some((*id, app.clone()));
                }
            });
            let Some((id, app)) = choice else { return };
            let Some(live) = station.task.locked().as_ref().filter(|t| t.thread == owner).map(|t| t.live.clone()) else { return };
            if station.with_session(&owner, &lease, |s| s.expiring && s.window == id && s.waiting.is_none()
                && s.dispatching.is_none() && s.visual.review(now_ms()).is_none()) != Some(true) { return }
            if live.extend_window(&owner, &lease, id, &app) { prime_window(&live, &owner); }
        }));
    }

    pub fn session_options(&self, owner: &str) -> Option<(String, bool, bool)> {
        let task = self.task.try_lock().ok()?;
        let task = task.as_ref().filter(|t| t.thread == owner && t.blocks.load(Ordering::SeqCst) == 0)?;
        let sessions = task.sessions.try_lock().ok()?;
        let s = sessions.as_ref().filter(|s| s.visual.is_window())?;
        Some((s.lease.clone(), s.visual.is_opted_in(), s.trace.state() != TraceState::Off))
    }

    /// Only the person's host can change either opt-in. The relay has no operation for it.
    pub fn set_session_options(&self, owner: &str, lease: &str, visual: bool, trace: bool) {
        let recorder = self.with_session(owner, lease, |session| {
            if !visual { session.invalidate(); }
            session.visual.set_opt_in(visual);
            if trace && session.trace.state() == TraceState::Off {
                session.trace = TraceRecorder::start();
            }
            (!trace && session.trace.state() != TraceState::Off).then(|| (std::mem::take(&mut session.trace), session.window))
        });
        if let Some(Some((recorder, window))) = recorder {
            flush_trace(recorder, &self.run, visual_live::protection(window));
        }
        self.refresh_overlay();
    }

    /// The capture worker alone supplies the verified frame and fresh protection flags.
    fn observed_surface(&self, owner: &str, lease: &str, anchor: Option<SurfaceAnchor>, frame: &ui::Frame, live: &Live) {
        let flags = anchor.as_ref().map_or((true, true), |a| visual_live::protection(a.window_id));
        let pause = self.with_session(owner, lease, |session| {
            let Some(anchor) = anchor.filter(|_| !flags.0 && !flags.1 && session.dispatching.is_none()) else {
                session.invalidate();
                session.record(TraceEventKind::Verify, "failed", flags);
                return false;
            };
            let result = session.visual.retain_frame(anchor, frame.png.clone());
            session.frame = result.is_ok().then(|| frame.id.clone());
            session.record(TraceEventKind::Verify, if result.is_ok() { "succeeded" } else { "failed" }, flags);
            result == Err(crate::screen::attended_visual::plan::SurfaceError::NotCalm)
        });
        if pause == Some(true) && live.controller().lease_of(owner).as_deref() == Some(lease) { live.hold(owner); }
        self.refresh_overlay();
    }

    pub fn visual_tool(&self, sender: &str, lease: &str) -> Option<Value> {
        self.with_session(sender, lease, |session| mcp::visual_tool(&session.visual)).flatten()
    }

    /// F8 and preview marks share the hook's lease. The native preview consumes
    /// the point once and converts it to coordinates within this same window.
    pub fn pointer_mark(&self, owner: &str) -> Option<ui::Rect> {
        let (lease, ..) = self.session_options(owner)?;
        let mark = host::mark(&lease)?;
        self.overlay(owner, |place, _| mark.within(&place?)).flatten()
    }

    /// Only the card currently visible for this lease can consume a physical shortcut.
    pub fn shortcut(&self, owner: &str, lease: &str, card: Option<host::Card>) -> Option<host::Card> {
        if card.is_none() {
            host::display(None);
            return None;
        }
        let card = self.with_session(owner, lease, |s| {
            if host::options(lease).is_some_and(|(o, _)| o.preview()) { return None }
            match card {
                Some(host::Card::Visual(token)) if !s.visual.review(now_ms()).is_some_and(|r| r.token() == token) => None,
                _ => card,
            }
        }).flatten();
        if host::display(card) && self.platform.lent_app_in_front() == Some(true) { card } else { None }
    }

    pub fn automatic(&self, owner: &str, lease: &str, risky: bool) -> bool {
        self.with_session(owner, lease, |_| host::automatic(lease, risky)) == Some(true)
    }

    // A held owner may be away from this Thread. Verify the original
    // binding and queued blocks before disclosing even a pause.
    fn bound_task(&self, sender: &str) -> Option<(Arc<Live>, Arc<Bridge>)> {
        let known = self.seen.locked().threads.get(sender)?.clone();
        let task = self.task.locked();
        let task = task.as_ref().filter(|t| t.thread == sender && t.blocks.load(Ordering::SeqCst) == 0
            && Arc::ptr_eq(&known, &t.facts))?;
        Some((task.live.clone(), task.bridge.clone()))
    }

    pub fn visual_call(&self, sender: &str, lease: &str, arguments: &Value) -> Value {
        if arguments["op"] == "propose" && let Some((live, _)) = self.bound_task(sender) && live.offers(sender)
            && live.controller().lease_facts(sender).is_some_and(|f| f.id == lease && f.paused) { return paused() }
        let flags = self.trace_flags(sender, lease);
        let mut decision = None;
        let mut request_access = None;
        let answer = self.with_session(sender, lease, |session| {
            let proposing = arguments["op"] == "propose";
            let options = host::options(lease).map(|v| v.0).unwrap_or_default();
            if proposing && (host::input_blocked() || session.dispatching.is_some() || options.preview()) { return closed() }
            if proposing && !session.can_act {
                request_access = session.visual.requested_step(arguments, now_ms());
                return visual_live::stopped(0, "view_only_wait_for_control_then_preview_again");
            }
            if proposing && options.mode == host::ExecutionMode::StepConfirm
                && arguments["actions"].as_array().is_some_and(|steps| steps.len() > 1)
            {
                return visual_live::stopped(0, "submit_one_step_for_confirmation");
            }
            let reply = mcp::visual_call(&mut session.visual, arguments);
            if reply["isError"] == true {
                session.record(TraceEventKind::Refusal, "denied", flags);
            } else if proposing {
                session.record(TraceEventKind::VisualProposal, "requested", flags);
                if let Some(review) = session.visual.review(now_ms()) {
                    let action = review.action();
                    let token = review.token();
                    if session.block_risk && !routine_visual(&action) {
                        let _ = session.visual.reject_pending(token);
                        session.record(TraceEventKind::Refusal, "denied", flags);
                        return visual_live::stopped(0, "risk_blocked");
                    }
                    let auto = host::automatic(lease, !routine_visual(&action));
                    if auto {
                        decision = Some((token, None));
                    } else {
                        // Single inputs also need the actual completion count
                        // and readback on the originating MCP connection.
                        let (send, receive) = mpsc::channel();
                        decision = Some((token, Some((receive, review.deadline_ms()))));
                        session.waiting = Some((token, send));
                    }
                }
            }
            reply
        });
        if let Some(step) = request_access {
            let bridge = self.task.locked().as_ref().filter(|t| t.thread == sender).map(|t| t.bridge.clone());
            if let Some(bridge) = bridge && self.with_session(sender, lease, |s| !s.can_act) == Some(true) {
                bridge.describe_work(sender, &step, "");
            }
        }
        if answer.is_some() && arguments["op"] != "status" { self.refresh_overlay(); }
        let Some((token, wait)) = decision else { return answer.unwrap_or_else(closed) };
        let automatic = wait.is_none();
        if let Some((receive, until)) = wait
            && receive.recv_timeout(std::time::Duration::from_millis(until.saturating_sub(now_ms()))).is_err()
        {
            self.reject_visual_token(token);
            return visual_live::stopped(0, "visual_review_closed");
        }
        let _delivery = host::delivering();
        if host::input_blocked() { self.reject_visual_token(token); return closed() }
        self.execute_visual(token, automatic)
    }

    /// One call of the tool, as the window's side of the relay hands it over from the process of an agent. `sender` is the Thread that the window verified of the line the call came
    /// on, and no word of the call itself names a Thread: what it says in `arguments` is the agent's request and nothing more (a request that names a Thread, a lease or a host is
    /// refused by the agent's adapter). It is answered only for the Thread that the open task is for, and only while the window still says of that Thread what it said at the Go (its agent, its
    /// pane, a person at it): the end that a change posts (`thread_began`) waits to run, and what was agreed to for one agent is never served to another in the meantime. Any other sender, and every
    /// call while nothing is open, is refused and reaches no window.
    pub fn relay(&self, sender: &str, arguments: &Value) -> Value {
        let live = self.bound_task(sender);
        Self::measured(arguments, || match live {
            Some((live, bridge)) => {
                if let Some(lease) = live.controller().lease_of(sender) { self.discard_input(&live, sender, &lease); }
                let count = arguments["buttons"].as_array().map_or(1, Vec::len);
                if arguments == &json!({"op":"preview"}) {
                    return self.preview_window(&live, sender, arguments);
                }
                if matches!(arguments["op"].as_str(), Some("act" | "show" | "replay")) {
                    if !live.offers(sender) { return closed() }
                    let Some(facts) = live.controller().lease_facts(sender) else {
                        return refused(Code::NoLease, "no window is lent to this Thread");
                    };
                    if facts.paused { return paused() }
                    if arguments["op"] != "act" { return live.call(sender, arguments) }
                    if let Some(buttons) = arguments["buttons"].as_array()
                        && live.controller().blocks_risk(sender, &facts.id) == Some(true)
                        && buttons.iter().any(|b| !b.as_str().is_some_and(attended::control::routine_button))
                    {
                        return refused(Code::Denied, "Risky actions are blocked.");
                    }
                    let _delivery = host::delivering();
                    if facts.authority == attended::Authority::Do {
                        if host::input_blocked() || self.with_session(sender, &facts.id, |s| s.can_act) != Some(true) { return closed() }
                        if facts.frame.is_some() && arguments["buttons"].as_array().is_some_and(|b| !b.is_empty())
                            && self.platform.lent_app_in_front() == Some(false)
                            && (live.hand_over(sender).is_err() || self.platform.lent_app_in_front() != Some(true)) {
                            return closed();
                        }
                        if host::input_blocked() || live.controller().lease_of(sender).as_ref() != Some(&facts.id) { return closed() }
                    }
                    let run = || live.call(sender, arguments);
                    #[cfg(target_os = "macos")]
                    let run = || super::mac::batch(run);
                    let reply = bridge.with_steps(sender, count, run);
                    self.access_reply(&live, &bridge, sender, &facts.id, &reply);
                    reply
                } else {
                    live.call(sender, arguments)
                }
            }
            None => closed(),
        })
    }

    fn measured(arguments: &Value, run: impl FnOnce() -> Value) -> Value {
        // A probe can distinguish model and transport time from local
        // execution without logging the utterance, title, tree or result.
        let timed = std::env::var_os("CURSIO_VOICE_PROBE_WORDS").is_some();
        let timing = timed.then(std::time::Instant::now);
        let kind = match arguments["op"].as_str() {
            Some("preview") => "preview",
            Some("act") if arguments.get("buttons").is_some() => "list",
            Some("act") => "act",
            _ => "other",
        };
        if timing.is_some() { println!("Window tool {kind} begin"); }
        let result = run();
        if let Some(start) = timing {
            println!("Window tool {kind} {} ms", start.elapsed().as_millis());
            if result["isError"] == true {
                // Classify local refusals without logging screen data, user words or tool arguments.
                let mode = if arguments.get("buttons").is_some() { "ordered" }
                    else if arguments.get("button").is_some() { "named" }
                    else if arguments.get("selector").is_some() { "selector" } else { "other" };
                let data = result.pointer("/content/0/text").and_then(Value::as_str)
                    .and_then(|text| serde_json::from_str::<Value>(text).ok());
                let code = data.as_ref().and_then(|d| d.pointer("/evidence/code")).and_then(Value::as_str);
                let name = match code {
                    Some(c @ ("occluded" | "failed")) => c,
                    Some(c @ ("malformed" | "stale" | "bad_request" | "denied" | "paused" | "no_match"
                        | "scope" | "no_lease" | "not_connected" | "ambiguous" | "view_only" | "unsupported"
                        | "wrong_frame" | "missing" | "pending" | "unverified" | "unconfirmed" | "lost" | "busy")) => c,
                    _ => "other",
                };
                println!("Window refused {mode} {name}");
            }
        }
        result
    }

    /// The server of `thread`'s agent says that it listed the tool for its client, as the answer to the client's own list, under the yes that `name` names. It is noted only when that is the yes that the
    /// Thread holds now (`lease` is the id of its lease, and the name is made of it): a name of a yes that went, or of another Thread's, is nothing. The note is of that lease alone.
    pub fn client_listed(&self, thread: &str, name: &str, lease: Option<&str>) {
        let Some(lease) = lease.filter(|lease| crate::screen::attended_agent::mcp::mark_of(lease) == name) else { return };
        self.listed.locked().insert(thread.to_string(), lease.to_string());
    }

    /// Whether the client of `thread`'s agent was offered the tool under the lease `lease`, the one that the Thread holds now: it asked for the list and was given the tool under that very yes.
    pub fn offered_under(&self, thread: &str, lease: &str) -> bool {
        self.listed.locked().get(thread).is_some_and(|listed| listed == lease)
    }

    /// The picture that the agent of `thread` was handed in its last look has been written to it: the person's screen shows it (`ui::Event::Seen`) with where the window stood, as the platform says now,
    /// so that a ring over it is placed by the window and not by the screen. Nothing is shown of a Thread that holds no share, and a display is shown with no place: nothing is drawn over its picture.
    pub fn looked_at(&self, thread: &str, mut frame: ui::Frame) {
        let mut window = None;
        self.face.with(&mut |strip| {
            if strip.is_of(thread) {
                window = strip.live().and_then(|live| match live.scope {
                    ui::Scope::Window { id, .. } => Some(id),
                    ui::Scope::Display { .. } => None,
                });
            }
        });
        if let Some(id) = window {
            frame.at = self.platform.window_place(id).map(|place| ui::Rect::new(place.x, place.y, place.w, place.h));
        }
        // A ticket, lease and controller frame must all name the delivered picture.
        let current = self.task.locked().as_ref().filter(|t| t.thread == thread).map(|t| t.live.clone());
        if let Some(live) = current
            && let Some((lease, true, _)) = self.session_options(thread)
            && let Some(facts) = live.controller().lease_facts(thread)
            && facts.id == lease && facts.frame.as_deref() == Some(frame.id.as_str())
        {
            let anchor = window.zip(frame.at.clone()).and_then(|(window_id, place)| {
                let bounds = crate::screen::attended_visual::plan::SurfaceRect {
                    x: place.x, y: place.y, width: place.w, height: place.h,
                };
                let (display_id, scale_factor) = visual_live::display(window_id, bounds)?;
                #[cfg(all(windows, feature = "windows-automation"))]
                let bounds = crate::screen::attended_visual::win_driver::window_points(bounds, scale_factor);
                Some(SurfaceAnchor { window_id, generation: facts.generation, bounds, display_id, scale_factor,
                    frame_sha256: crate::sha256::hex(frame.png.as_slice()) })
            });
            self.observed_surface(thread, &lease, anchor, &frame, &live);
        }
        self.face.with(&mut |strip| {
            if strip.is_of(thread) {
                strip.apply(ui::Event::Seen(frame.clone()));
            }
        });
    }

    /// What the Voice screen shows for the Thread that is open in front of the person: none where none is open or it holds no share.
    pub fn voice(&self) -> Option<ui::Voice> {
        let selected = self.seen.locked().selected.clone()?;
        let mut shown = None;
        self.face.with(&mut |strip| shown = strip.voice(&selected));
        shown
    }

    // ---- opening and closing ------------------------------------------------------------------------------------------------

    /// The person's Go for `owner`: verified against what the window says, then the assembly is opened for that Thread alone and the request goes on to it.
    fn begin(&self, owner: &str, request: ui::Request, pressed_at: u64, chosen: Option<Arc<ThreadFacts>>, block_risk: bool) {
        if self.stops.load(Ordering::SeqCst) != pressed_at {
            return;
        }
        let (selected, facts) = {
            let seen = self.seen.locked();
            (seen.selected.clone(), seen.threads.get(owner).cloned())
        };
        if selected.as_deref() != Some(owner) {
            return self.refused(owner, "that Thread is not the one open in front of you: press Share in it");
        }
        let Some(facts) = facts else { return self.refused(owner, "that Thread has no agent running here") };
        // A Thread that no person is at (an Automation's, or one that another agent started) would be refused every call by the door: the Go is refused here, where the person can read why.
        let Some(chosen) = chosen else {
            return self.refused(owner, "that Thread is not the one open in front of you: press Share in it");
        };
        if !chosen.a_person_is_at_it || !facts.a_person_is_at_it {
            return self.refused(owner, "that Thread was not started by you: a window is lent only to a Thread that you began");
        }
        // The yes is for who the card said would get the window. An agent that was switched in since is not who the person was asked about: they choose the window again and see the new one.
        if let ui::Request::Grant { recipient, .. } = &request
            && (!is_the_agent(&recipient.agent, &facts.agent) || !Arc::ptr_eq(&chosen, &facts))
        {
            return self.refused(owner, "the agent of that Thread was switched since you were asked: choose the window again to see who gets it");
        }
        // Whatever is pressed ends a picture that was shown, but the yes that names it: any other press is not a yes to that picture, and it is not kept for one that comes later.
        if !matches!(&request, ui::Request::Grant { scope: ui::Scope::Display { .. }, picture: Some(_), .. }) {
            self.forget_preview();
        }
        // A whole screen is shown to the person before it is lent: the Go on the card that warned them asks for the picture of it, and the press that follows the picture is the yes to that picture.
        if let ui::Request::Grant { scope: ui::Scope::Display { id, .. }, picture, .. } = &request {
            let Some(picture) = picture else { return self.preview(owner, *id, facts, pressed_at) };
            if !self.is_the_picture_shown(owner, *id, picture, &facts) {
                return self.refused(owner, "what you were shown is not there any more: choose the screen again to be shown it");
            }
        }
        let is_a_screen = matches!(&request, ui::Request::Grant { scope: ui::Scope::Display { .. }, .. });
        let mut task = self.task.locked();
        if self.stops.load(Ordering::SeqCst) != pressed_at { return }
        // One task at a time: what the last Go made is over when the next one is pressed. The strip shows what this Go begins, so the end of the share that it replaces is no word for it.
        if let Some(old) = task.take() {
            old.bridge.leave_the_strip();
            old.live.close();
        }
        let window = match &request {
            ui::Request::Grant { scope: ui::Scope::Window { id, .. }, .. } => *id,
            _ => 0,
        };
        match self.open_for(owner, &facts, window) {
            Ok(opened) => {
                if block_risk { opened.live.controller().block_risky_actions(); }
                let bridge = opened.bridge.clone();
                *task = Some(opened);
                drop(task);
                bridge.request(request);
            }
            Err(why) => {
                drop(task);
                if is_a_screen {
                    // The yes was not made, and the picture that was shown for it is not left for another.
                    self.platform.withdraw_screen();
                }
                self.refused(owner, &why);
            }
        }
    }

    /// The Go on the card of a whole screen, which said that everything on it is shown: the picture of the screen that the person is to be asked about is made for them alone
    /// (`Platform::peek_display`: they were warned by the card, which a preview of a whole screen always is), and their card is given it. Nothing is opened, bound or lent, and the picture is kept
    /// for the yes that follows it. One that cannot be made is told in words, and the person is not asked.
    fn preview(&self, owner: &str, display: u32, facts: Arc<ThreadFacts>, pressed_at: u64) {
        // One share at a time: what an earlier Go made is over when the next one is pressed.
        let old = self.task.locked().take();
        if let Some(old) = old {
            old.bridge.leave_the_strip();
            old.live.close();
        }
        let peek = match self.platform.peek_display(display, true) {
            Ok(peek) => peek,
            Err(why) => return self.refused(owner, &why),
        };
        if self.stops.load(Ordering::SeqCst) != pressed_at {
            // The person stopped while it was being made: what they were shown is not kept.
            return self.platform.withdraw_screen();
        }
        let id = peek.id.clone();
        *self.previewed.locked() = Some(Previewed { owner: owner.to_string(), display, picture: id.clone(), facts });
        let picture = ui::Picture { id: id.clone(), width: peek.width, height: peek.height, png: Arc::new(peek.png) };
        let mut shown = false;
        self.face.with(&mut |strip| {
            if strip.is_of(owner) {
                strip.apply(ui::Event::Pictured(picture.clone()));
                shown = matches!(strip.step(), ui::Step::Preview(card) if card.picture.as_ref().is_some_and(|held| held.id == id));
            }
        });
        if !shown {
            // The card is gone (the person cancelled or stopped while the picture was being made, or the Thread closed): what they were shown is not kept.
            self.forget_preview();
        }
    }

    /// Whether `picture` is the one that was shown to `owner`, of the screen `display`, in the Thread as it is now (`facts`). What was kept is used up by the yes, and by what refuses it: a picture that
    /// is not the one kept is no yes, and the adapter is told to forget what it holds, so that nothing else can use it.
    fn is_the_picture_shown(&self, owner: &str, display: u32, picture: &str, facts: &Arc<ThreadFacts>) -> bool {
        let held = self.previewed.locked().take();
        let same = held.is_some_and(|held| held.owner == owner && held.display == display && held.picture == picture && Arc::ptr_eq(&held.facts, facts));
        if !same {
            self.platform.withdraw_screen();
        }
        same
    }

    /// What the person was shown of a screen is taken back: the card that showed it is cancelled, another press replaces it, or the Thread it was for changed. It never waits.
    fn forget_preview(&self) {
        let held = self.previewed.locked().take();
        if held.is_some() {
            self.platform.withdraw_screen();
        }
    }

    /// The same, if what was shown is on the card of `thread`.
    fn forget_preview_of(&self, thread: &str) {
        let held = self.previewed.locked().as_ref().is_some_and(|held| held.owner == thread);
        if held {
            self.forget_preview();
        }
    }

    fn open_for(&self, owner: &str, facts: &Arc<ThreadFacts>, window: u32) -> Result<Task, String> {
        let blocks = Arc::new(AtomicUsize::new(0));
        let policy = GuardPolicy::new(Arc::new(Looking { blocks: blocks.clone(), facts: facts.clone(), station: self.me.clone(), platform: self.platform.clone() }));
        let live = Live::open(Consent::when(true), Some(policy.clone()), self.platform.clone(), self.agent.clone()).map_err(|refusal| refusal.reason)?;
        live.look_after_steps();
        policy.attach(live.controller());
        if let Err(refusal) = live.thread_began(owner, &facts.agent, &facts.initialize, facts.a_person_is_at_it) {
            live.close();
            return Err(refusal.reason);
        }
        let serial = self.serials.fetch_add(1, Ordering::SeqCst) + 1;
        let bridge = Bridge::new(live.clone(), self.face.clone(), self.run.clone());
        if let Some(talks) = self.talks.locked().clone() {
            bridge.join_talks(talks);
        }
        let station = self.me.clone();
        bridge.on_over(move || {
            if let Some(station) = station.upgrade() {
                station.finish(serial);
            }
        });
        let sessions = follow_lease(&live, window, self.run.clone(), self.me.clone());
        Ok(Task { sessions, serial, blocks, thread: owner.to_string(), live, bridge, facts: facts.clone() })
    }

    /// Closes what is open: the lease is taken back, the Thread is let go, the doors are shut and nothing is left behind. Only the task `serial` names: an end that was
    /// noticed late is not the end of the task that came after it.
    fn finish(&self, serial: u64) {
        let task = {
            let mut held = self.task.locked();
            if held.as_ref().is_some_and(|task| task.serial == serial) { held.take() } else { None }
        };
        if let Some(task) = task {
            task.live.close();
        }
    }

    fn finish_later(&self, previous: &Arc<ThreadFacts>) {
        let serial = self.task.locked().as_ref().filter(|task| Arc::ptr_eq(&task.facts, previous)).map(|task| task.serial);
        let (Some(serial), Some(station)) = (serial, self.me.upgrade()) else { return };
        (self.run)(Box::new(move || station.finish(serial)));
    }

    /// The strip is told that the share did not begin, in words.
    fn refused(&self, owner: &str, why: &str) {
        self.face.with(&mut |strip| {
            if strip.is_of(owner) {
                strip.apply(ui::Event::Ended(ui::EndWhy::Refused(why.to_string())));
            }
        });
    }
}

impl ui::Controller for Station {
    fn request(&self, request: ui::Request) {
        if let ui::Request::Grant { owner, .. } = &request {
            let (owner, Some(station)) = (owner.clone(), self.me.upgrade()) else { return };
            let pressed_at = self.stops.load(Ordering::SeqCst);
            let chosen = {
                let seen = self.seen.locked();
                seen.threads.get(&owner).filter(|_| seen.selected.as_ref() == Some(&owner)).cloned()
            };
            // Snapshot the picker before the asynchronous arm can consume it.
            let mut block_risk = false;
            if let ui::Request::Grant { scope: ui::Scope::Window { id, .. }, .. } = &request {
                self.face.with(&mut |ui| {
                    block_risk = ui.window_grant().is_some_and(|g| g.owner == owner && g.window == *id
                        && g.access == ui::WindowAccess::ActBlockRisk);
                });
            }
            (self.run)(Box::new(move || station.begin(&owner, request, pressed_at, chosen, block_risk)));
            return;
        }
        if matches!(request, ui::Request::Stop(_)) {
            self.stops.fetch_add(1, Ordering::SeqCst);
            // What the person was shown of a screen goes with the card that showed it, and a stop is the card cancelled.
            self.forget_preview();
        }
        if matches!(request, ui::Request::Pause) {
            return self.queue_hold(None);
        }
        if matches!(request, ui::Request::Resume | ui::Request::FrontAndResume { .. }) {
            let selected = {
                let seen = self.seen.locked();
                seen.selected.as_ref().and_then(|id| seen.threads.get(id)).cloned()
            };
            if !self.task.locked().as_ref().is_some_and(|t| t.blocks.load(Ordering::SeqCst) == 0
                && selected.as_ref().is_some_and(|f| Arc::ptr_eq(f, &t.facts))) { return }
        }
        // Everything else is about a share that is open. What is pressed when none is open is not a yes to anything.
        let bridge = self.task.locked().as_ref().map(|task| {
            if matches!(request, ui::Request::Stop(_)) {
                task.blocks.fetch_add(1, Ordering::SeqCst);
                host::local_input(true, false);
                if let Some(session) = task.sessions.locked().as_mut() { session.waiting = None; }
            }
            task.bridge.clone()
        });
        match (bridge, &request) {
            (Some(bridge), _) => bridge.request(request),
            (None, ui::Request::Listen(_)) => self.face.with(&mut |strip| strip.apply(ui::Event::Listening(false))),
            (None, _) => {}
        }
    }

    // The screens that the platform lends to be looked at, as the list of what to show offers them, the main one first. It is asked of the platform when the list opens, before any Go: nothing
    // is open for it, and what is asked is only which screens are there.
    fn displays(&self) -> Vec<ui::Scope> {
        self.platform.displays().into_iter().map(|(id, name)| ui::Scope::Display { id, name }).collect()
    }

    // The person pressed a window in the list. Who it is now is noted by the platform and kept until they choose again: the yes that follows (the Go, and the right to work after it) is to that window
    // and to none that has come to have its number by then. It is asked on the person's press, on the interface thread, so the platform only reads and notes, and nothing is opened or lent for it.
    fn chosen(&self, _owner: &str, scope: &ui::Scope, listed: Option<Program>) {
        if let ui::Scope::Window { id, .. } = scope {
            self.platform.window_chosen(*id, listed);
        }
    }
}

// A coordinate or agent-written summary cannot prove that a button is harmless.
// Named controls use the native AX guard. Unidentified input stays on the review card.
fn routine_visual(action: &VisualAction) -> bool {
    match action {
        VisualAction::Wait { .. } | VisualAction::Scroll { .. } | VisualAction::Hover { .. } => true,
        VisualAction::Batch(batch) => batch.actions.iter().all(routine_visual),
        _ => false,
    }
}

/// What a call is told when window control is not open for the Thread that made it: as every refusal of the tool is told, and the same word the host uses for a tool that is not offered.
fn closed() -> Value {
    refused(Code::NotConnected, "window control is not open for this Thread: the person opens it with Share")
}

fn paused() -> Value {
    refused(Code::Paused, "the lease is held back: the person lets it go on")
}

fn refused(code: Code, reason: &str) -> Value {
    let answer = json!({ "ok": false, "reason": reason, "evidence": { "code": code.word() } });
    json!({ "content": [{ "type": "text", "text": answer.to_string() }], "isError": true })
}

/// Whether the agent that a card named, as the person read it (`Claude`, `Claude Code`), is the agent whose card of Cursio's has this key (`claude`): the same agent by whichever of its names.
/// A name that no card knows is nobody's.
fn is_the_agent(shown: &str, key: &str) -> bool {
    crate::vendors::by_name(shown).is_some_and(|named| crate::vendors::by_key(key) == Some(named))
}

/// The station of the app, once the window has made it.
static APP: OnceLock<Arc<Station>> = OnceLock::new();

/// The app's station: none before the window made it, and none on a computer that has no adapter for its windows.
pub fn the_app() -> Option<Arc<Station>> {
    APP.get().cloned()
}

#[cfg(any(test, test_support))]
thread_local! {
    /// The station that the test running on this thread made in the place of the app's (`isolated`), read only by the wait for the tool: the app's own is never made in a test, and what the window
    /// tells the app's station each frame is not told to this one. A thread that made none sees none, so a test cannot lend its station to another.
    static STAND_IN: std::cell::RefCell<Option<Arc<Station>>> = const { std::cell::RefCell::new(None) };
}

/// The station that the wait for the tool reads: the app's, and in a test the one that the test made.
#[cfg(any(test, test_support))]
fn station_for_the_wait() -> Option<Arc<Station>> {
    STAND_IN.with(|stood| stood.borrow().clone()).or_else(the_app)
}

#[cfg(not(any(test, test_support)))]
fn station_for_the_wait() -> Option<Arc<Station>> {
    the_app()
}

/// Whether what is said to the agent of a Thread is to wait, because the window is lent to the Thread (`lent`) and the client of its agent has not been offered the tool under that very yes
/// (`offered`, `Station::offered_under`). Both live transports can report a written list. A file cannot.
pub fn tool_awaited(door: crate::vendors::ToolsDoor, lent: bool, offered: bool) -> bool {
    lent && !offered && matches!(door, crate::vendors::ToolsDoor::Stdio | crate::vendors::ToolsDoor::Http)
}

/// `tool_awaited` for the Thread `thread` whose agent is `who`, as the window stands now, and the mark of the yes that the window is lent to the Thread under (the name made of the lease's id and not the
/// id, as the window's process names it; none where it is not lent), both from one reading of the lease: the lease that the Thread holds, whether its client was offered the tool under it, and the card
/// of the agent. A Thread that holds no lease, an agent that no card knows and an app with no station wait for nothing. The mark is what tells the call whether a Thread that is ready again is so
/// because the client listed the tool under the person's Go, or because of a Stop or another Go (`voice::turns::Facts::lent_under`).
pub fn tool_wait_of(who: &str, thread: &str) -> (bool, Option<String>) {
    let lease = crate::screen::attended::live().and_then(|live| live.controller().lease_of(thread));
    let mark = lease.as_deref().map(crate::screen::attended_agent::mcp::mark_of);
    let Some(agent) = crate::vendors::by_name(who) else { return (false, mark) };
    let Some(station) = station_for_the_wait() else { return (false, mark) };
    let offered = lease.as_deref().is_some_and(|lease| station.offered_under(thread, lease));
    let door = agent.spec().tools_door;
    if door == crate::vendors::ToolsDoor::Http && !crate::screen::attended_agent::capabilities::offered_here(agent.spec().id) {
        return (false, mark);
    }
    (tool_awaited(door, lease.is_some(), offered), mark)
}

/// How often the platform's word of the lease is taken in.
#[cfg(target_os = "macos")]
const POLL_EVERY: std::time::Duration = std::time::Duration::from_millis(200);

/// Makes the app's station on a computer that has an adapter for its windows, and starts the poll that takes the platform's word of the lease in. None where the poll cannot be kept:
/// a lease that nobody watches for the person's own input is not lent. It opens nothing and joins nothing: the strip is joined by `plug`, and the Go is what opens.
#[cfg(target_os = "macos")]
pub fn start() -> Option<Arc<Station>> {
    if let Some(station) = APP.get() {
        return Some(station.clone());
    }
    let station = Station::new(Arc::new(super::MacPlatform), Arc::new(super::AgentAdapter::of_the_program()), Arc::new(super::bridge::Desktop), super::bridge::threads());
    let ticking = Arc::downgrade(&station);
    std::thread::Builder::new()
        .name("window-control-poll".to_string())
        .spawn(move || {
            while let Some(station) = ticking.upgrade() {
                station.poll();
                drop(station);
                std::thread::sleep(POLL_EVERY);
            }
        })
        .ok()?;
    Some(APP.get_or_init(|| station).clone())
}

/// How often the platform's word of the lease is taken in.
#[cfg(windows)]
const POLL_EVERY: std::time::Duration = std::time::Duration::from_millis(200);

/// Makes the app's station on a PC, with the platform that lends one window to be looked at (`attended_win::shipped`), and starts the poll that takes the platform's word of the lease in, which is
/// also where a lease whose window was closed ends. None where window control is not offered on a PC (`attended_win::OFFERED`, which it is not yet), and none where the poll cannot be kept. As on a
/// Mac it opens nothing and joins nothing: the strip is joined by `plug`, and the Go is what opens.
#[cfg(windows)]
pub fn start() -> Option<Arc<Station>> {
    if !crate::screen::attended_win::OFFERED {
        return None;
    }
    if let Some(station) = APP.get() {
        return Some(station.clone());
    }
    let station = Station::new(crate::screen::attended_win::shipped(), Arc::new(super::AgentAdapter::of_the_program()), Arc::new(super::bridge::Desktop), super::bridge::threads());
    let ticking = Arc::downgrade(&station);
    std::thread::Builder::new()
        .name("window-control-poll".to_string())
        .spawn(move || {
            while let Some(station) = ticking.upgrade() {
                station.poll();
                drop(station);
                std::thread::sleep(POLL_EVERY);
            }
        })
        .ok()?;
    Some(APP.get_or_init(|| station).clone())
}

mod covered;
pub use covered::{covered_reply, covered_words};
mod spoken_press;
pub use spoken_press::{PressResult, press_result};
#[cfg(any(test, test_support))]
pub use spoken_press::voice_press;

/// The realtime agent may hand off a request, never a program to run.
/// Keep the original task and the original permission throughout the turn.
pub fn window_handoff(thread: &str, mark: &str, words: &str, cancelled: Arc<AtomicBool>,
    adviser: Option<&mut crate::screen::attended::Adviser<'_>>,
) -> Option<crate::screen::attended::SpokenResult> {
    window_handoff_while(thread, mark, words, cancelled, adviser, || true)
}

pub fn window_handoff_while(thread: &str, mark: &str, words: &str, cancelled: Arc<AtomicBool>,
    adviser: Option<&mut crate::screen::attended::Adviser<'_>>, granted: impl Fn() -> bool,
) -> Option<attended::SpokenResult> {
    let station = station_for_the_wait()?;
    let selected = || {
        let seen = station.seen.locked();
        if seen.selected.as_deref() != Some(thread) { return None }
        seen.threads.get(thread).filter(|facts| facts.a_person_is_at_it).cloned()
    };
    let known = selected()?;
    let active = || {
        station.task.locked().as_ref().filter(|task| task.thread == thread
            && task.blocks.load(Ordering::SeqCst) == 0 && Arc::ptr_eq(&task.facts, &known))
            .map(|task| (task.live.clone(), task.serial))
    };
    let (live, serial) = active()?;
    let grant = live.controller().lease_facts(thread)?;
    if grant.authority != crate::screen::attended::Authority::Do
        || grant.paused || grant.scope != crate::screen::attended::Scope::Window
        || crate::screen::attended_agent::mcp::mark_of(&grant.id) != mark { return None }
    let current = || {
        !cancelled.load(Ordering::Acquire) && granted()
            && selected().is_some_and(|facts| Arc::ptr_eq(&facts, &known))
            && active().is_some_and(|(_, current)| current == serial)
            && live.controller().lease_facts(thread).is_some_and(|now| now.id == grant.id && !now.paused
                && now.window == grant.window && now.generation == grant.generation && now.authority == grant.authority)
    };
    let mut acted_in_front = false;
    let mut left_window = false;
    let reply = live.follow_window_goal(thread, mark, words, cancelled.clone(), adviser, |args| {
        if left_window || !current() { return closed() }
        let front = station.platform.lent_app_in_front();
        if front == Some(false) {
            // A new window may have taken focus between the receipt and
            // this next preview. Never read or click through it.
            left_window = acted_in_front;
            return closed();
        }
        let result = Station::measured(args, || live.call(thread, args));
        // A separate Settings window can take focus without replacing the
        // original lease. Never inspect that new window or press behind it.
        if args["op"] == "act" && front == Some(true) {
            acted_in_front = true;
            left_window = station.platform.lent_app_in_front() == Some(false);
        }
        result
    });
    if !current() { return None }
    if left_window { return Some(attended::SpokenResult::NeedsNewWindow) }
    reply
}


#[cfg(any(test, test_support))]
#[test]
fn global_control_enter_is_consumed_only_by_the_displayed_card() {
    let app = isolated::Isolated::new(39);
    let owner = "shortcut-owner";
    app.up(owner);
    app.go(owner);
    let station = station_for_the_wait().unwrap();
    let lease = app.lease_of(owner).unwrap();
    let show = |id| station.shortcut(owner, &lease, Some(host::Card::Ask(1, id)));
    assert_eq!(show(1), None);
    assert!(host::approve());
    assert_eq!(show(2), None);
    assert!(host::approve());
    assert_eq!(show(2), Some(host::Card::Ask(1, 2)));
    assert_eq!(show(2), None);
    assert!(host::approve());
    assert_eq!(station.shortcut(owner, "old", Some(host::Card::Ask(1, 2))), None);
    assert!(!host::approve());
    app.stop();
}

#[cfg(any(test, test_support))]
#[test]
fn always_allows_routine_batches_but_never_an_unverified_target() {
    use crate::screen::attended_visual::plan::{ActionBatch, NormPoint};
    let options = host::Options { policy: host::AppControlPolicy::Always, ..host::Options::default() };
    let at = NormPoint { u: 0.5, v: 0.5 };
    let automatic = |step| {
        let batch = VisualAction::Batch(ActionBatch {
            actions: vec![VisualAction::Wait { ms: 100 }, step], deadline_ms: 5000,
        });
        options.automatic(!routine_visual(&batch))
    };
    assert!(automatic(VisualAction::Scroll { at, delta_y: 1 }));
    assert!(automatic(VisualAction::Hover { at }));
    let confirm = host::Options { mode: host::ExecutionMode::StepConfirm, ..options };
    assert!(!confirm.automatic(!routine_visual(&VisualAction::Hover { at })));
    assert!(!automatic(VisualAction::Click { at }));
    assert!(!automatic(VisualAction::Key { key: "delete".into(), modifiers: Vec::new() }));
    for (name, allowed) in [("Green", true), ("Delete", false), ("Password", false)] {
        let review = attended::Review { target: name.into(), kind: "click", preview: None };
        assert_eq!(options.automatic(!host::routine(&review)), allowed);
    }
}

#[cfg(any(test, test_support))]
#[test]
fn visual_consent_belongs_to_one_active_lease() {
    let app = isolated::Isolated::new(37);
    let owner = "visual-owner";
    app.up(owner);
    app.go(owner);
    let station = station_for_the_wait().unwrap();
    let lease = app.lease_of(owner).unwrap();
    assert!(station.visual_tool(owner, &lease).is_none());
    assert_eq!(station.with_session(owner, &lease, |s| s.trace.state()), Some(TraceState::Off));
    station.set_session_options(owner, &lease, true, false);
    assert!(station.visual_tool(owner, &lease).is_some());
    assert!(station.visual_tool("other", &lease).is_none());
    assert!(station.visual_tool(owner, "old").is_none());
    assert_eq!(station.visual_call(owner, &lease, &json!({"op":"status"}))["isError"], false);
    app.press(ui::Intent::Pause);
    assert!(station.visual_tool(owner, &lease).is_none());
    app.press(ui::Intent::Resume);
    // Pause discarded all evidence. The same grant still owns its visual permission.
    assert!(station.visual_tool(owner, &lease).is_some());
    assert_eq!(station.with_session(owner, &lease, |s| s.frame.is_none()), Some(true));
    app.stop();
    app.go(owner);
    assert!(station.visual_tool(owner, &app.lease_of(owner).unwrap()).is_none());
    app.stop();
}

#[cfg(test)]
#[test]
fn the_picker_arms_once_and_a_send_waits_for_the_host_and_the_strip() {
    use crate::screen::attended_host::tests::THREAD;
    for access in [ui::WindowAccess::Act, ui::WindowAccess::Point, ui::WindowAccess::Watch] {
        let scene = tests::scene();
        scene.thread(THREAD);
        scene.station.select(Some(THREAD));
        let request = scene.card(THREAD, "Claude");
        scene.station.face.with(&mut |ui| {
            ui.track_window(access);
            let start = ui.control_stamp();
            assert!(ui.queue_window_turn(THREAD, start));
            assert!(!ui.queue_window_turn("other", start));
            assert!(!ui.window_armed((start.0, start.1 + 1)));
            assert!(ui.finish_window().is_none());
        });
        let weak = Arc::downgrade(&scene.station);
        *scene.machine.during_arm.locked() = Some(Arc::new(move || {
            weak.upgrade().unwrap().face.with(&mut |ui| {
                assert!(matches!(ui.step(), ui::Step::Starting(_)));
                assert!(!ui.window_grant().unwrap().armed);
            });
        }));
        scene.station.request(request);
        // Keep the worker queued until after submission. No polling deadline.
        assert!(matches!(scene.step(), ui::Step::Starting(_)));
        scene.settle();
        let live = scene.station.task.locked().as_ref().unwrap().live.clone();
        let facts = live.controller().lease_facts(THREAD).unwrap();
        assert_eq!(facts.authority == attended::Authority::Do, access.acts());
        assert_eq!(scene.machine.said().iter().filter(|s| s.starts_with("arm ")).count(), 1);
        assert_eq!(scene.station.visual_tool(THREAD, &facts.id).is_some(), access != ui::WindowAccess::Watch);
        scene.station.face.with(&mut |ui| {
            assert!(ui.finish_window().is_none());
            ui.strip_is(true);
            let done = ui.finish_window().unwrap();
            assert_eq!((done.window, done.access), (7, access));
            assert!(done.sent.is_some());
            assert!(ui.finish_window().is_none());
        });
        scene.press(ui::Intent::Stop);
        assert!(scene.station.visual_tool(THREAD, &facts.id).is_none());
    }
}

#[cfg(test)]
#[test]
fn a_conversation_retires_steps_but_only_a_person_can_resume_after_takeover() {
    use crate::screen::attended_host::tests::THREAD;
    let scene = tests::scene();
    scene.thread(THREAD);
    scene.station.select(Some(THREAD));
    let request = scene.card(THREAD, "Claude");
    scene.station.face.with(&mut |ui| ui.track_window(ui::WindowAccess::Act));
    scene.station.request(request);
    scene.settle();
    let live = scene.station.task.locked().as_ref().unwrap().live.clone();
    let lease = live.controller().lease_of(THREAD).unwrap();
    let mut stamp = (0, 0);
    scene.station.face.with(&mut |ui| {
        ui.strip_is(true);
        ui.finish_window().unwrap();
        stamp = ui.control_stamp();
    });
    let controller = live.controller();
    controller.talk_began(THREAD, "speech", 0);
    controller.talk_spoke(THREAD, "speech");
    assert!(host::input_blocked());
    assert!(controller.lease_facts(THREAD).is_some_and(|f| f.id == lease && !f.paused && f.frame.is_none()));
    scene.station.turn_sent(THREAD, stamp);
    scene.settle();
    assert!(!host::input_blocked());
    assert!(scene.station.visual_tool(THREAD, &lease).is_some());
    assert!(controller.signal(attended::Signal::ManualInput));
    scene.station.turn_sent(THREAD, stamp);
    scene.settle();
    assert!(controller.lease_facts(THREAD).unwrap().paused);
    assert!(scene.station.visual_tool(THREAD, &lease).is_none());
    scene.press(ui::Intent::Resume);
    assert!(scene.station.visual_tool(THREAD, &lease).is_some());
    scene.station.set_session_options(THREAD, &lease, false, false);
    scene.station.with_session(THREAD, &lease, |s| s.expiring = true).unwrap();
    scene.station.face.with(&mut |ui| stamp = ui.control_stamp());
    scene.station.extend(THREAD.into(), lease.clone(), stamp);
    scene.settle();
    let renewed = controller.lease_facts(THREAD).unwrap();
    assert_ne!(renewed.id, lease);
    assert!(renewed.left_ms <= crate::screen::attended_guard::MOST_LEASE_MS);
    assert!(scene.station.visual_tool(THREAD, &renewed.id).is_none());
    scene.press(ui::Intent::Stop);
}

#[cfg(test)]
pub(in crate::screen::attended_host) mod tests;
#[cfg(any(test, test_support))]
pub mod isolated;
#[cfg(test)]
mod isolated_tests;
#[cfg(test)]
mod spoken_press_tests;
#[cfg(test)]
mod access_tests;
#[cfg(all(test, target_os = "macos"))]
mod identity_tests;
#[cfg(test)]
mod refusal_tests;
#[cfg(test)]
mod screen_tests;
#[cfg(test)]
mod target_tests;
#[cfg(test)]
mod windows_tests;
#[cfg(test)]
mod window_tests;

#[cfg(test)]
mod lease_safety_tests {
    use super::*;
    use crate::screen::attended_host::tests::{THREAD, said};
    use crate::screen::attended_visual::plan::SurfaceRect;

    #[test]
    fn switch_blocks_immediately_then_reports_pause_until_a_fresh_resume() {
        let scene = tests::scene();
        let station = &scene.station;
        scene.thread(THREAD);
        scene.thread(tests::OTHER);
        station.select(Some(THREAD));
        scene.go(THREAD);
        scene.press(ui::Intent::Access(ui::Reach::Work));
        let live = station.task.locked().as_ref().unwrap().live.clone();
        let lease = live.controller().lease_of(THREAD).unwrap();
        let look = || {
            let (reply, failed) = said(&station.relay(THREAD, &json!({"op":"preview"})));
            assert!(!failed, "{reply}");
            let tree = &reply["tree"];
            let save = tree["root"]["children"].as_array().unwrap().iter().find(|c| c["name"] == "Save").unwrap();
            json!({"op":"act","frame":tree["frame"],"selector":{"id":save["id"]},"action":{"kind":"press"}})
        };
        let old = look();
        let code = |sender: &str, action: &Value| said(&station.relay(sender, action)).0["evidence"]["code"].clone();
        station.select(Some(tests::OTHER));
        assert_eq!(code(THREAD, &old), "not_connected");
        scene.settle();
        let calls = scene.port.handed.locked().len();
        assert_eq!(code(tests::OTHER, &old), "not_connected");
        assert_eq!(code(THREAD, &old), "paused");
        assert_eq!(code(THREAD, &json!({"op":"act","buttons":["Save","Open"]})), "paused");
        assert_eq!(calls, scene.port.handed.locked().len());
        station.select(Some(THREAD));
        assert_eq!(code(THREAD, &old), "paused");
        scene.press(ui::Intent::Resume);
        assert_eq!(live.controller().lease_of(THREAD), Some(lease));
        assert!(!scene.machine.asked.locked().iter().any(|r| r["op"] == "act"));
        let (reply, failed) = said(&station.relay(THREAD, &look()));
        assert!(!failed, "{reply}");
        assert_eq!(scene.machine.asked.locked().iter().filter(|r| r["op"] == "act").count(), 1);
    }

    #[test]
    fn blocked_picker_choice_survives_the_strip_and_refuses_mixed_visual_input() {
        let scene = tests::scene();
        let station = &scene.station;
        scene.thread(THREAD);
        station.select(Some(THREAD));
        let request = scene.card(THREAD, "Claude");
        station.face.with(&mut |ui| ui.track_window(ui::WindowAccess::ActBlockRisk));
        station.request(request);
        scene.settle();
        station.face.with(&mut |ui| {
            ui.strip_is(true);
            assert!(ui.finish_window().is_some());
        });
        let live = station.task.locked().as_ref().unwrap().live.clone();
        let facts = live.controller().lease_facts(THREAD).unwrap();
        assert_eq!(live.controller().blocks_risk(THREAD, &facts.id), Some(true));
        let digest = "ab".repeat(32);
        station.with_session(THREAD, &facts.id, |s| {
            s.visual.set_verified_anchor(SurfaceAnchor {
                window_id: 7, generation: facts.generation.clone(), display_id: 1, scale_factor: 1.0,
                bounds: SurfaceRect { x: 0., y: 0., width: 300., height: 200. }, frame_sha256: digest.clone(),
            }).unwrap();
        }).unwrap();
        let args = json!({"op":"propose","frame_sha256":digest,"actions":[
            {"kind":"wait","ms":100},{"kind":"click","at":{"u":0.5,"v":0.5}}]});
        let (reply, failed) = said(&station.visual_call(THREAD, &facts.id, &args));
        assert!(failed && reply["reason"] == "risk_blocked", "{reply}");
        assert!(station.pending_visual_review().is_none());
        // Even a review inserted independently of the proposal path cannot
        // pass the same lock used to approve and take the native attempt.
        let token = station.with_session(THREAD, &facts.id, |s| {
            let _ = mcp::visual_call(&mut s.visual, &args);
            s.visual.review(now_ms()).unwrap().token()
        }).unwrap();
        assert!(station.approve_visual_token(token).is_err());
        assert!(station.pending_visual_review().is_none());
    }
}
