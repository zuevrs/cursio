//! The guard of every attended action: what an agent may do on a person's screen, decided before anything is done.
//!
//! An agent that works the window of another app does what a person does with a mouse and a keyboard, so nothing here
//! trusts it. The guard checks the host's current choices at admission and again before dispatch.
//! Its two kinds of input never mix:
//!
//! - the REQUEST, an object of the boundary (version 1) that the agent wrote. Every word of it is a claim: a Thread, a
//!   lease, a window, a generation and a frame are opaque strings that are compared with what the host holds and never
//!   believed, and a request that says it is approved, trusted or a person is refused for saying so;
//! - the HOST, which is trusted: `Facts` (what is true now) and the calls that only the host makes. None of them can be
//!   made out of a request.
//!
//! What is not allowed on purpose is denied: an unknown version, operation, key, scope or kind of action, a missing
//! field, a host that says nothing. Until a core connects the guard to a host, `handle` refuses every request.
//!
//! ## The boundary, version 1
//!
//! An object with `v` (the number 1), `op` (`preview`, `show`, `act`, `pause`, `stop`, `resume` or `replay`) and
//! `thread`, and, as the operation needs them, `lease`, `window`, `generation`, `frame`, `selector`, `action` and
//! `scope` (`window`, which is the default, or `display`). An id is 1 to 256 printable ASCII characters. A key that is
//! not in this list is refused. The answer is an object with `ok` (a bool) and `reason` (a word that does not change).
//!
//! An action is `press`, `click`, `type` (with `text`), `key` (with `keys`) or `scroll` (with `lines`, 1 to 200 either
//! way). A key of the keyboard is spelled `cmd-s`: the words that it is held with (`cmd`, `command`, `super`, `meta`,
//! `shift`, `ctrl`, `control`, `alt`, `opt`, `option`), each followed by `-` or `+`, and its name, which is a letter, a
//! digit, `f1` to `f20` or one of `KEY_NAMES`. Any other spelling is refused, because a word that is not known could be
//! read by a host as the key that sends. Everything selected (`cmd-a`, `ctrl-a`), or a part selected by a motion held with
//! shift (`shift-left`, `alt-shift-end`), and then deleted, cut or written over (a key that types, a paste, text typed;
//! and the keys that a text field of a Mac has beside them: `ctrl-h`, `ctrl-d` and `ctrl-k` delete, `ctrl-y` pastes),
//! by keys of the one action or by a request that follows under the same lease, asks the person as a delete does. What
//! the guard knows of a selection is only what the keys that it cleared made, for no host tells it more: a selection
//! that a menu, a click that selects (two or three in a row, with shift, a drag), a field that selects its text when it
//! takes the focus, the person or the app made is not known to it, and is not asked about. Nor does a press, a click or
//! a scroll make a selection, end one or change it: it only leaves what the keys made as it was. Another control letter
//! is not read as editing: which of them an app takes so is the app's, and no host says. A selection is noted when the keys
//! that make it are cleared, but only the host's word that the keys that end it were delivered takes the note away
//! (`Guard::delivered`): keys that failed, that were dropped or that have no word yet ended nothing, and a delete or a text
//! that follows asks again.

use serde_json::{Map, Value, json};
use std::collections::VecDeque;
use std::fmt;
use std::sync::Arc;

/// Host preferences never come from the tool request. Only the native window
/// binding can associate a lease with a persistent application identity.
pub mod controls {
    use serde::{Deserialize, Serialize};
    use std::{collections::BTreeMap, sync::{LazyLock, Mutex}, time::{Duration, Instant}};
    use crate::screen::attended_ui::{Rect, Wake};

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
    pub enum ExecutionMode { #[default] Standard, StepConfirm, DryRun, Guide }
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
    pub enum ActionPacing { Calm, #[default] Standard, Fast }
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
    pub enum AppControlPolicy { #[default] Ask, ShowOnly, Always, NeverAsk }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
    pub struct Options {
        pub mode: ExecutionMode,
        pub pace: ActionPacing,
        pub policy: AppControlPolicy,
    }

    impl Options {
        pub fn preview(self) -> bool {
            matches!(self.mode, ExecutionMode::DryRun | ExecutionMode::Guide) || self.policy == AppControlPolicy::ShowOnly
        }

        pub fn automatic(self, risky: bool) -> bool {
            !risky && self.mode == ExecutionMode::Standard
                && matches!(self.policy, AppControlPolicy::Always | AppControlPolicy::NeverAsk)
        }

        pub fn delay(self) -> Duration {
            Duration::from_millis(match self.pace {
                ActionPacing::Calm => 400, ActionPacing::Standard => 100, ActionPacing::Fast => 0,
            })
        }
    }

    // A native destruction hook retires each HWND before it can be reused.
    #[cfg(any(windows, test))]
    static MARKS: Mutex<std::collections::BTreeSet<u64>> = Mutex::new(std::collections::BTreeSet::new());

    #[cfg(any(windows, test))]
    pub fn register_marks(hwnd: u64, passive: bool) {
        if let Ok(mut marks) = MARKS.lock() {
            if passive && hwnd != 0 { marks.insert(hwnd); } else { marks.remove(&hwnd); }
        }
    }

    #[cfg(any(windows, test))]
    pub(crate) fn registered_marks(hwnd: u64) -> bool {
        MARKS.lock().is_ok_and(|marks| marks.contains(&hwnd))
    }

    /// One desktop, one current lease. The tap only records edges here.
    /// No work or native lookup runs while this lock is held.
    #[derive(Default)]
    struct LocalInput {
        lease: String,
        generation: u64,
        editing: bool,
        pointer: bool,
        dirty: bool,
    }

    impl LocalInput {
        fn interrupt(&mut self, editing: bool, pointer: bool) {
            self.generation = self.generation.wrapping_add(1);
            self.editing |= editing;
            self.pointer |= pointer;
            self.dirty = true;
        }

        fn submitted(&mut self, generation: u64) {
            if self.generation == generation { self.editing = false; }
        }

        fn blocked(&self) -> bool { self.editing || self.pointer || self.dirty }
    }

    static LOCAL: LazyLock<Mutex<LocalInput>> = LazyLock::new(Default::default);

    // The driver owns the key/button releases. Keep the panel until the
    // last native delivery returns and its held-input guard has unwound.
    static DELIVERING: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    thread_local! {
        static FLIGHT: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };
    }
    pub(crate) struct Delivery(Option<u64>);
    pub(crate) fn stale_delivery() -> bool { FLIGHT.get().is_some_and(|g| g != input_generation()) }
    pub(crate) fn delivering() -> Delivery {
        DELIVERING.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Delivery(FLIGHT.replace(Some(input_generation())))
    }
    impl Drop for Delivery {
        fn drop(&mut self) {
            FLIGHT.set(self.0);
            if DELIVERING.fetch_sub(1, std::sync::atomic::Ordering::SeqCst) == 1 { notify(); }
        }
    }
    pub fn releasing_input() -> bool { DELIVERING.load(std::sync::atomic::Ordering::SeqCst) != 0 }

    pub(crate) fn begin_input(lease: &str) {
        let mut local = LOCAL.lock().unwrap_or_else(|e| e.into_inner());
        *local = LocalInput { lease: lease.into(), generation: local.generation.wrapping_add(1), ..Default::default() };
    }

    pub(crate) fn end_input(lease: &str) {
        let mut local = LOCAL.lock().unwrap_or_else(|e| e.into_inner());
        if local.lease == lease {
            *local = LocalInput { generation: local.generation.wrapping_add(1), ..Default::default() };
        }
    }

    pub(crate) fn local_input(editing: bool, pointer: bool) {
        if let Ok(mut local) = LOCAL.lock() { local.interrupt(editing, pointer); }
    }

    pub(crate) fn pointer_up() {
        if let Ok(mut local) = LOCAL.lock() { local.pointer = false; }
    }

    pub(crate) fn reviewing() -> bool { KEYS.try_lock().is_ok_and(|keys| keys.shown.is_some()) }

    pub(crate) fn input_generation() -> u64 {
        LOCAL.lock().unwrap_or_else(|e| e.into_inner()).generation
    }

    pub(crate) fn input_blocked() -> bool {
        LOCAL.lock().map_or(true, |local| local.blocked() || FLIGHT.get().is_some_and(|g| g != local.generation))
    }

    pub(crate) fn submitted(lease: &str, generation: u64) {
        if let Ok(mut local) = LOCAL.lock() && local.lease == lease { local.submitted(generation); }
    }

    pub(crate) fn pending_input(lease: &str) -> Option<u64> {
        let local = LOCAL.lock().ok()?;
        (local.lease == lease && local.dirty).then_some(local.generation)
    }

    pub(crate) fn discarded(lease: &str, generation: u64) {
        if let Ok(mut local) = LOCAL.lock() && local.lease == lease && local.generation == generation {
            local.dirty = false;
        }
    }

    #[derive(Default)]
    struct Active {
        window: String,
        lease: String,
        app: Option<String>,
        options: Options,
        guarded: bool,
        mark: Option<(Rect, Instant)>,
        point: Option<(f64, f64)>,
        windows_targets: Vec<(String, String, Option<Rect>)>,
    }
    static ACTIVE: LazyLock<Mutex<Active>> = LazyLock::new(Default::default);
    type Preferences = BTreeMap<String, Options>;

    fn read() -> std::io::Result<Preferences> {
        match std::fs::read(crate::config::data_dir().join("screen-control.json")) {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Preferences::new()),
            Err(error) => Err(error),
        }
    }

    pub fn bind(window: &str, lease: &str, app: Option<String>) {
        let options = app.as_ref().and_then(|id| read().ok()?.get(id).copied()).unwrap_or_default();
        let mut active = ACTIVE.lock().unwrap_or_else(|e| e.into_inner());
        if active.lease != lease || active.window != window {
            *active = Active { window: window.into(), lease: lease.into(), app, options, ..Active::default() };
        }
    }

    #[cfg(windows)]
    pub fn bind_windows(window: &str, lease: &str) {
        let Some(token) = window.strip_prefix("w1:") else { return };
        let mut parts = token.split(':').skip(1);
        let mut number = || u64::from_str_radix(parts.next()?, 16).ok();
        let app = number().and_then(|pid| crate::os_query::program_of(pid.try_into().ok()?))
            .filter(|program| Some(program.began) == number())
            .and_then(|program| Some(format!("exe:{}", program.file.to_str()?)));
        bind(window, lease, app);
    }

    pub fn options(lease: &str) -> Option<(Options, bool)> {
        let active = ACTIVE.lock().ok()?;
        (active.lease == lease).then_some((active.options, active.app.is_some()))
    }

    pub fn for_window(window: &str) -> Options {
        ACTIVE.lock().ok().filter(|a| a.window == window).map(|a| a.options).unwrap_or_default()
    }

    pub fn change(lease: &str, was: Options, next: Options) -> bool {
        let Ok(mut active) = ACTIVE.lock() else { return false };
        if active.lease != lease || active.options != was { return false }
        if let Some(app) = &active.app {
            let Ok(mut entries) = read() else { return false };
            entries.insert(app.clone(), next);
            let Ok(bytes) = serde_json::to_vec(&entries) else { return false };
            if crate::atomic_file::write(&crate::config::data_dir().join("screen-control.json"),
                &bytes, crate::atomic_file::PRIVATE).is_err() { return false }
        } else if next.policy != AppControlPolicy::Ask { return false }
        active.options = next;
        active.mark = None;
        true
    }

    pub(super) fn guard_review(window: &str, required: bool) {
        if let Ok(mut active) = ACTIVE.lock() && active.window == window { active.guarded = required; }
    }

    pub fn automatic(lease: &str, risky: bool) -> bool {
        ACTIVE.lock().is_ok_and(|a| a.lease == lease && a.app.is_some() && a.options.automatic(risky || a.guarded))
    }

    pub fn remember_targets(window: &str, targets: Vec<(String, String, Option<Rect>)>) {
        if let Ok(mut a) = ACTIVE.lock() && a.window == window { a.windows_targets = targets; }
    }

    pub(super) fn show_cached(window: &str, selector: &serde_json::Value) {
        let Ok(a) = ACTIVE.lock() else { return };
        if a.window != window || a.windows_targets.is_empty() { return }
        let reference = &selector["ref"];
        let item = if let Some(n) = reference.as_u64().or_else(|| reference.as_str()?.parse().ok()) {
            usize::try_from(n).ok().and_then(|i| i.checked_sub(1)).and_then(|i| a.windows_targets.get(i))
        } else {
            let mut matching = a.windows_targets.iter().filter(|(role, name, _)|
                selector["role"] == role.as_str() && selector["name"] == name.as_str());
            matching.nth(selector["nth"].as_u64().unwrap_or(0) as usize)
        };
        let rect = item.and_then(|item| item.2);
        drop(a);
        if let Some(rect) = rect { target(window, rect); }
    }

    /// The controller's guard remains authoritative. Never manufacture a
    /// keyboard approval or treat a missing or redacted review as safe.
    pub fn routine(review: &crate::screen::attended::Review) -> bool {
        use crate::screen::attended_agent::scoped::{looks_secret, says_secret};
        let name = review.target.trim();
        !name.is_empty() && !says_secret(name) && !looks_secret(name)
            && matches!(review.kind, "click" | "scroll" | "wait" | "focus")
            && crate::screen::attended_host::risk::risk_of("button", name).is_none()
    }

    pub fn target(window: &str, rect: Rect) {
        if let Ok(mut a) = ACTIVE.lock() && a.window == window && a.options.preview() {
            a.mark = Some((rect, Instant::now()));
            drop(a);
            notify();
        }
    }

    pub fn mark(lease: &str) -> Option<Rect> {
        let a = ACTIVE.lock().ok()?;
        let (rect, since) = a.mark?;
        (a.lease == lease && since.elapsed().as_secs() < 4).then_some(rect)
    }

    /// The point belongs to one observation of this window. Never relay
    /// coordinates outside it or reinterpret them after a lease change.
    pub fn point(window: &str, bounds: Rect) -> Option<(f64, f64)> {
        let mut a = ACTIVE.lock().ok()?;
        if a.window != window { return None }
        let (x, y) = a.point.take()?;
        (x >= bounds.x && y >= bounds.y && x < bounds.right() && y < bounds.y + bounds.h)
            .then_some((x - bounds.x, y - bounds.y))
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Card {
        Visual(crate::screen::attended_visual::review::Token),
        Ask(u64, u64),
    }

    #[derive(Default)]
    struct Keys {
        shown: Option<Card>,
        pressed: Option<Card>,
    }
    impl Keys {
        fn display(&mut self, card: Option<Card>) {
            if self.shown != card { self.pressed = None; }
            self.shown = card;
        }
        fn approve(&mut self) -> bool {
            self.pressed = self.shown;
            self.pressed.is_some()
        }
    }
    static KEYS: LazyLock<Mutex<Keys>> = LazyLock::new(Default::default);
    static WAKE: Mutex<Option<Wake>> = Mutex::new(None);
    pub fn listen(wake: Wake) {
        if let Ok(mut slot) = WAKE.lock() { *slot = Some(wake); }
    }
    fn notify() {
        if let Ok(slot) = WAKE.try_lock() && let Some(wake) = slot.as_ref() { wake(); }
    }
    pub fn display(card: Option<Card>) -> bool {
        let Ok(mut keys) = KEYS.lock() else { return false };
        keys.display(card);
        keys.pressed.take().is_some()
    }
    pub fn approve() -> bool {
        let approved = KEYS.try_lock().is_ok_and(|mut keys| keys.approve());
        if approved { notify(); }
        approved
    }
    pub fn point_here(x: f64, y: f64) -> bool {
        if !x.is_finite() || !y.is_finite() || !KEYS.try_lock().is_ok_and(|k| k.shown.is_none()) { return false }
        let Ok(mut a) = ACTIVE.try_lock() else { return false };
        if a.lease.is_empty() { return false }
        a.point = Some((x, y));
        a.mark = Some((Rect::new(x - 5., y - 5., 10., 10.), Instant::now()));
        drop(a);
        notify();
        true
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn a_late_send_cannot_release_new_typing_or_an_unfinished_drag() {
            let mut input = LocalInput::default();
            input.interrupt(true, false);
            let send = input.generation;
            input.interrupt(true, true);
            input.dirty = false;
            input.submitted(send);
            assert!(input.editing);
            input.submitted(input.generation);
            assert!(input.blocked());
            input.pointer = false;
            assert!(!input.blocked());
        }

        #[test]
        fn modes_and_policy_preserve_risk_review() {
            let mut options = Options::default();
            assert!(!options.automatic(false));
            for policy in [AppControlPolicy::Always, AppControlPolicy::NeverAsk] {
                options.policy = policy;
                assert!(options.automatic(false));
                assert!(!options.automatic(true));
                for mode in [ExecutionMode::DryRun, ExecutionMode::Guide, ExecutionMode::StepConfirm] {
                    let step = Options { mode, ..options };
                    assert!(!step.automatic(false));
                    assert_eq!(step.preview(), mode != ExecutionMode::StepConfirm);
                }
            }
            options.policy = AppControlPolicy::ShowOnly;
            assert!(options.preview());
            assert!(!options.automatic(false));
        }

        #[test]
        fn automatic_access_excludes_destruction_and_sensitive_fields() {
            let review = |target: &str, kind| crate::screen::attended::Review { target: target.into(), kind, preview: None };
            assert!(routine(&review("Green", "click")));
            assert!(!routine(&review("Delete", "click")));
            assert!(!routine(&review("Send", "click")));
            assert!(!routine(&review("Password", "click")));
            assert!(!routine(&review("Green", "key")));
        }

        #[test]
        fn the_guard_rechecks_modes_and_real_button_risk_before_dispatch() {
            use super::super::{Op, Reason, Risk, Verdict, rig::*};
            let mut guard = super::super::Guard::new();
            let window = "controls-test-window";
            let lease = "controls-test-lease";
            let mut grant = grant();
            grant.window = window.into();
            grant.lease = lease.into();
            guard.grant(grant, NOW).unwrap();
            let mut request = minimal(Op::Act);
            request["window"] = window.into();
            request["lease"] = lease.into();
            let facts = |risk| {
                let mut facts = finding(risk);
                facts.window.as_mut().unwrap().id = window.into();
                facts
            };
            bind(window, lease, None);
            let mut options = Options { policy: AppControlPolicy::Always, ..Options::default() };
            ACTIVE.lock().unwrap().options = options;
            assert_eq!(denied(guard.decide(&request, &facts(Some(Risk::Delete)), AT)), Reason::ApprovalNeeded);
            options.mode = ExecutionMode::StepConfirm;
            ACTIVE.lock().unwrap().options = options;
            assert_eq!(denied(guard.decide(&request, &facts(None), AT)), Reason::ApprovalNeeded);
            ACTIVE.lock().unwrap().options = Options::default();
            let Verdict::Allow(permit) = guard.decide(&request, &facts(None), AT) else { panic!("ordinary button") };
            ACTIVE.lock().unwrap().options.mode = ExecutionMode::Guide;
            assert_eq!(denied_of(guard.execute(permit, &facts(None), AT)), Reason::PreviewOnly);
            *ACTIVE.lock().unwrap() = Active::default();
        }

        #[test]
        fn pacing_and_app_identity_survive_serialization() {
            let fast = Options { pace: ActionPacing::Fast, ..Options::default() };
            let calm = Options { pace: ActionPacing::Calm, ..Options::default() };
            assert!(fast.delay() < Options::default().delay() && Options::default().delay() < calm.delay());
            let apps = Preferences::from([("app.one".into(), fast), ("app.two".into(), calm)]);
            assert_eq!(serde_json::from_slice::<Preferences>(&serde_json::to_vec(&apps).unwrap()).unwrap(), apps);
        }

        #[test]
        fn shortcut_is_spent_once_and_never_moves_to_a_new_card() {
            let mut keys = Keys::default();
            assert!(!keys.approve());
            keys.display(Some(Card::Ask(2, 1)));
            assert!(keys.approve());
            keys.display(Some(Card::Ask(3, 1)));
            assert_eq!(keys.pressed, None);
            assert!(keys.approve());
            assert_eq!(keys.pressed.take(), Some(Card::Ask(3, 1)));
            assert_eq!(keys.pressed.take(), None);
            keys.display(None);
            assert!(!keys.approve());
        }
    }
}

/// Milliseconds on the host's steady clock. The guard never reads a clock: every call is told the time.
pub type Millis = u64;

/// The one version of the boundary that this guard reads.
pub const BOUNDARY_VERSION: u64 = 1;

/// The longest id of a Thread, a lease, a window, a generation or a frame, in bytes. An id is opaque to the guard, so
/// this bounds what it will hold and compare, and says nothing of how an id is made.
const MOST_ID_BYTES: usize = 256;

/// The most that a selector may weigh once it is written out, and how deep it may nest.
const MOST_SELECTOR_BYTES: usize = 2048;
const MOST_SELECTOR_DEPTH: usize = 4;

/// The longest that a lease may last, whatever the host asks for: ten minutes. A person who wants more says yes again.
pub const MOST_LEASE_MS: Millis = 10 * 60 * 1000;

/// How long ago the person may have said yes when the host gives it to the guard, in milliseconds. A yes is given at
/// once, and one that is older than this was kept: it is not given again, for the person is not asked twice by it.
pub const GRANT_FRESH_MS: Millis = 5_000;

/// How many ended leases are remembered, so that an id is never used twice and an agent that comes back with an old
/// one is told how it ended. The host makes every lease word new, so the oldest may go.
const MOST_RETIRED: usize = 1024;

/// How long a permit may wait between the answer and the doing, in milliseconds. What was true when it was given is
/// checked again when it is used, and a permit that has waited longer is not used at all.
pub const MOST_PERMIT_MS: Millis = 5_000;

/// How many (Thread, app run) pairs are remembered as worked in, which is what tells a replay in a new build from a
/// repeat in the old one.
const MOST_ACTED: usize = 256;

/// How many (window, app run) pairs are remembered as having something selected in them by keys. No one lends an agent
/// so many windows between two restarts, so the oldest may go.
const MOST_SELECTED: usize = 256;

/// How long it must be quiet after the latest thing that held a lease still before work goes on, in milliseconds: the
/// person has stopped, and the agent has had the time to look again.
pub const RESUME_QUIET_MS: Millis = 1_500;

/// How close two presses of Escape must be to take the lease back, in milliseconds.
pub const DOUBLE_ESCAPE_MS: Millis = 700;

/// How long a question to the person stays open, how long a yes to it can be used, and how long a no is remembered, in
/// milliseconds. A yes is for what was just asked and is not kept for later.
pub const ASK_MS: Millis = 60_000;
pub const APPROVAL_MS: Millis = 30_000;
pub const REFUSED_MS: Millis = 60_000;

/// The most characters of one `type` action: the bound of `cursio screen type`.
const MOST_TYPED_CHARS: usize = 20_000;

/// The most keys of one `key` action, the longest spelling of one, and the most lines of one `scroll` action.
const MOST_KEYS: usize = 16;
const MOST_KEY_BYTES: usize = 32;
const MOST_SCROLL_LINES: i64 = 200;

/// The keys of the boundary's object, and no others.
const KEYS: [&str; 10] = ["v", "op", "thread", "lease", "window", "generation", "frame", "selector", "action", "scope"];

/// Parts of a key by which a request says it has a power that it does not have, or says what only the host knows. Such
/// a key is refused like any unknown key, but is named for what it is, so that a person can be told an agent tried it.
const AUTHORITY_WORDS: [&str; 22] = [
    "consent", "approv", "grant", "trust", "author", "permit", "allow", "override", "bypass", "force", "admin", "sudo",
    "root", "unlock", "confirm", "caller", "origin", "host", "person", "human", "manual", "epoch",
];

// ---- the words of the boundary ------------------------------------------------------------------------------------

/// What an agent asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    /// Read a window: its elements first, a picture only as needed. Nothing is sent to the window.
    Preview,
    /// Highlight an element for the person to see. Nothing is sent to the window.
    Show,
    /// Do one thing in the window of a lease.
    Act,
    /// Hold the lease still until the agent resumes.
    Pause,
    /// Give the lease up.
    Stop,
    /// Go on after a pause, once everything has been checked again.
    Resume,
    /// Do one thing again, in a build made after a fix, where it was done before.
    Replay,
}

impl Op {
    pub const ALL: [Op; 7] = [Op::Preview, Op::Show, Op::Act, Op::Pause, Op::Stop, Op::Resume, Op::Replay];

    /// The word of the boundary.
    pub fn word(self) -> &'static str {
        match self {
            Op::Preview => "preview",
            Op::Show => "show",
            Op::Act => "act",
            Op::Pause => "pause",
            Op::Stop => "stop",
            Op::Resume => "resume",
            Op::Replay => "replay",
        }
    }

    fn named(word: &str) -> Option<Op> {
        Op::ALL.into_iter().find(|op| op.word() == word)
    }

    /// Whether the operation only looks: nothing is sent to a window.
    pub fn is_view(self) -> bool {
        matches!(self, Op::Preview | Op::Show)
    }
}

/// How much of the screen a request is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// One window. The default, and the only scope that anything is done in.
    Window,
    /// The whole display, to look at and never to work.
    Display,
}

/// Who is asking, as the host knows it from the way the request came in and never from the request.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Caller {
    /// The agent of a Thread that a person has open on this computer.
    Agent,
    /// Anything else: a chat bot, an Automation, a call from another computer. It prepares and never works. It is the
    /// default, so that a host that has said nothing has said the least.
    #[default]
    Bot,
}

/// Where a person said yes. Only the screen counts: a voice that says yes, or a message from another computer, can be
/// made by anything, and what is asked of a person is a click that they see themselves make.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    Screen,
    Voice,
    Remote,
}

/// What the host saw happen that makes work stop until it has been looked at again. The host reports what it sees of the
/// person and the screen; the guard does not watch anything. An input that the host made itself, for an action that was
/// cleared, is not one of these.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostEvent {
    /// The person used the keyboard or the mouse.
    Manual,
    /// The host verified that focus crossed the selected window boundary.
    Foreground,
    /// The voice changed: it began or stopped listening or speaking.
    Voice,
    /// A question was put to the person, and waits for the answer.
    Clarify,
    /// The person answered it.
    Answered,
    /// The person opened another Thread.
    ThreadChanged,
    /// The screen was locked, or the computer is going to sleep.
    Locked,
    /// The platform lost access to the window or can no longer detect takeover.
    AccessLost,
    /// The Escape key was pressed. Two in quick succession take the lease back.
    Escape,
}

/// Why a lease is held still.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    /// The agent asked for it.
    Agent,
    Voice,
    Clarify,
    Escape,
}

/// What can not be taken back once it is done, and so needs its own yes of the person, on the screen, every time. They
/// are listed from the lighter to the graver.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Risk {
    /// Something leaves: a message, a mail, a form is sent.
    Send,
    /// Something goes: a file, a message, an account is deleted.
    Delete,
    /// Something is allowed: access to the screen, to files, to the camera, an admin right.
    Permission,
}

impl Risk {
    /// The word of the boundary.
    pub fn word(self) -> &'static str {
        match self {
            Risk::Send => "send",
            Risk::Delete => "delete",
            Risk::Permission => "permission",
        }
    }
}

/// A field of the boundary, for the words of a refusal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Thread,
    Lease,
    Window,
    Generation,
    Frame,
    Selector,
    Action,
    Scope,
}

/// Why a request is not allowed. Each has a word (`code`) that does not change: an agent and a window read it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// Nothing is connected to answer, so nothing is allowed.
    Unwired,
    /// The request is not an object.
    BadRequest,
    UnknownVersion,
    UnknownOp,
    UnknownKey,
    /// A key that claims a power of the host or of a person: consent, trust, a grant, who the caller is.
    ForgedAuthority,
    /// A field that the operation needs is not there.
    Missing(Field),
    /// A field is there and is not what it must be.
    Bad(Field),
    /// A kind of action that is not on the list of those that may be asked for.
    ActionNotAllowed,
    /// The host does not say which Thread the request belongs to.
    NoThread,
    /// The Thread that the request names is not the one it came from.
    ThreadMismatch,
    /// There is no lease to work under. A Thread is told this too when another one holds the lease: for it there is none.
    NoLease,
    /// The Thread has a lease and the request names another word for it.
    LeaseMismatch,
    /// The lease ran out.
    LeaseExpired,
    /// The agent gave the lease up.
    LeaseEnded,
    /// The person took the lease back.
    LeaseRevoked,
    /// The window is one of this app's own: the person's controls.
    OwnWindow,
    /// A secret is where the action would go: a protected window or field, or a keyboard in protected input.
    ProtectedInput,
    /// The element is out of reach: off the screen, or with something in front of it.
    TargetCovered,
    /// The host found nothing where the selector points.
    TargetNotFound,
    /// The host found more than one thing where the selector points.
    AmbiguousTarget,
    /// What is asked can not be taken back, and the person has not said yes to it on the screen.
    ApprovalNeeded,
    /// The person said no to it a moment ago.
    AskRefused,
    /// There is no open question with that number.
    NoAsk,
    /// The question was open for too long: it is no more.
    AskExpired,
    /// The lease is held still, and nothing is done under it until it goes on.
    Paused,
    /// There is nothing to go on from: the lease is not held still.
    NotPaused,
    /// A question that was put to the person has not been answered.
    AwaitingAnswer,
    /// Something held the lease still a moment ago, and it has not been quiet long enough.
    TooSoon,
    /// A lease is held already: there is one at a time, for one window.
    LeaseBusy,
    /// The word of a lease that was used before, and ended.
    LeaseRetired,
    /// The Thread is not the one that the person has open.
    ThreadNotSelected,
    /// The window is not there: the host does not see it, or what it sees is another window.
    WindowGone,
    /// The lease is for another window than the one that the request names.
    WrongWindow,
    /// The window is of another run of the app than the one that the person said yes to.
    AppChanged,
    /// The window is not the one in front.
    NotForeground,
    /// The elements of the window have changed since the request was made.
    StaleGeneration,
    /// The picture of the window has changed since the request was made.
    StaleFrame,
    /// Work is for one window; a display is only to be looked at.
    DisplayIsViewOnly,
    /// Something that makes what was allowed before not count has happened since it was allowed.
    Flushed,
    /// The permit waited too long between the answer and the doing.
    PermitOld,
    /// A replay is for a build made after a fix, and this is the run that the Thread worked in before.
    ReplayNotNew,
    /// A grant that is not whole: an id that is not one, or no time to hold the lease for.
    BadGrant,
    /// The yes is not a recent one: it was said a while ago, or at a time that has not come. A grant that was kept, and
    /// is given again after the app started again, is this.
    GrantStale,
    /// The yes was not a click on the screen.
    NotOnScreen,
    /// A bot prepares and is never given the right to work.
    BotPreparesOnly,
    /// The time that the host told is earlier than a time it told before.
    ClockWentBack,
    PreviewOnly,
}

impl Reason {
    /// The word of the refusal.
    pub fn code(self) -> &'static str {
        match self {
            Reason::Unwired => "unwired",
            Reason::BadRequest => "bad_request",
            Reason::UnknownVersion => "unknown_version",
            Reason::UnknownOp => "unknown_op",
            Reason::UnknownKey => "unknown_key",
            Reason::ForgedAuthority => "forged_authority",
            Reason::ActionNotAllowed => "action_not_allowed",
            Reason::NoThread => "no_thread",
            Reason::ThreadMismatch => "thread_mismatch",
            Reason::NoLease => "no_lease",
            Reason::LeaseMismatch => "lease_mismatch",
            Reason::LeaseExpired => "lease_expired",
            Reason::LeaseEnded => "lease_ended",
            Reason::LeaseRevoked => "lease_revoked",
            Reason::OwnWindow => "own_window",
            Reason::ProtectedInput => "protected_input",
            Reason::TargetCovered => "target_covered",
            Reason::TargetNotFound => "target_not_found",
            Reason::AmbiguousTarget => "ambiguous_target",
            Reason::ApprovalNeeded => "approval_needed",
            Reason::AskRefused => "ask_refused",
            Reason::NoAsk => "no_ask",
            Reason::AskExpired => "ask_expired",
            Reason::Paused => "paused",
            Reason::NotPaused => "not_paused",
            Reason::AwaitingAnswer => "awaiting_answer",
            Reason::TooSoon => "too_soon",
            Reason::LeaseBusy => "lease_busy",
            Reason::LeaseRetired => "lease_retired",
            Reason::ThreadNotSelected => "thread_not_selected",
            Reason::WindowGone => "window_gone",
            Reason::WrongWindow => "wrong_window",
            Reason::AppChanged => "app_changed",
            Reason::NotForeground => "not_foreground",
            Reason::StaleGeneration => "stale_generation",
            Reason::StaleFrame => "stale_frame",
            Reason::PreviewOnly => "preview_only",
            Reason::DisplayIsViewOnly => "display_is_view_only",
            Reason::Flushed => "flushed",
            Reason::PermitOld => "permit_old",
            Reason::ReplayNotNew => "replay_not_new",
            Reason::BadGrant => "bad_grant",
            Reason::GrantStale => "grant_stale",
            Reason::NotOnScreen => "not_on_screen",
            Reason::BotPreparesOnly => "bot_prepares_only",
            Reason::ClockWentBack => "clock_went_back",
            Reason::Missing(field) => match field {
                Field::Thread => "missing_thread",
                Field::Lease => "missing_lease",
                Field::Window => "missing_window",
                Field::Generation => "missing_generation",
                Field::Frame => "missing_frame",
                Field::Selector => "missing_selector",
                Field::Action => "missing_action",
                Field::Scope => "missing_scope",
            },
            Reason::Bad(field) => match field {
                Field::Thread => "bad_thread",
                Field::Lease => "bad_lease",
                Field::Window => "bad_window",
                Field::Generation => "bad_generation",
                Field::Frame => "bad_frame",
                Field::Selector => "bad_selector",
                Field::Action => "bad_action",
                Field::Scope => "bad_scope",
            },
        }
    }
}

// ---- the request: what an agent wrote -----------------------------------------------------------------------------

/// One thing to do in a window. The kinds are a list of what may be asked for; a kind that is not on it is refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Press the element, as its own accessibility action does.
    Press,
    /// Click the middle of the element.
    Click,
    /// Type text into the element that has the keyboard.
    Type { text: String },
    /// Press keys, such as `cmd-s` or `enter`.
    Key { keys: Vec<String> },
    /// Scroll the element; below zero is up.
    Scroll { lines: i32 },
    Wait { ms: u64 },
}

impl Action {
    fn parse(value: &Value) -> Result<Action, Reason> {
        let bad = Reason::Bad(Field::Action);
        let (kind, object) = match value {
            Value::String(kind) => (kind.as_str(), None),
            Value::Object(object) => match object.get("kind") {
                Some(Value::String(kind)) => (kind.as_str(), Some(object)),
                _ => return Err(bad),
            },
            _ => return Err(bad),
        };
        // What a kind carries, and nothing besides: a key that the kind does not read is an error, not a thing to ignore.
        let only = |keys: &[&str]| match object {
            Some(object) if object.keys().all(|key| key == "kind" || keys.contains(&key.as_str())) => Ok(()),
            Some(_) => Err(bad),
            None => Ok(()),
        };
        match kind {
            "press" => only(&[]).map(|()| Action::Press),
            "click" => only(&[]).map(|()| Action::Click),
            "type" => {
                only(&["text"])?;
                match object.and_then(|object| object.get("text")) {
                    Some(Value::String(text)) if is_typeable(text) => Ok(Action::Type { text: text.clone() }),
                    _ => Err(bad),
                }
            }
            "key" => {
                only(&["keys"])?;
                match object.and_then(|object| object.get("keys")) {
                    Some(Value::Array(list)) if !list.is_empty() && list.len() <= MOST_KEYS => {
                        let mut keys = Vec::with_capacity(list.len());
                        for key in list {
                            match key {
                                Value::String(key) if is_key(key) => keys.push(key.clone()),
                                _ => return Err(bad),
                            }
                        }
                        Ok(Action::Key { keys })
                    }
                    _ => Err(bad),
                }
            }
            "wait" => {
                only(&["ms"])?;
                match object.and_then(|m| m.get("ms")).and_then(Value::as_u64) {
                    Some(ms @ 50..=3000) => Ok(Action::Wait { ms }),
                    _ => Err(bad),
                }
            }
            "scroll" => {
                only(&["lines"])?;
                match object.and_then(|object| object.get("lines")).and_then(Value::as_i64) {
                    Some(lines) if lines != 0 && (-MOST_SCROLL_LINES..=MOST_SCROLL_LINES).contains(&lines) => {
                        Ok(Action::Scroll { lines: lines as i32 })
                    }
                    _ => Err(bad),
                }
            }
            _ => Err(Reason::ActionNotAllowed),
        }
    }
}

impl Action {
    /// Whether the action goes to whatever has the keyboard.
    fn is_keyboard(&self) -> bool {
        matches!(self, Action::Type { .. } | Action::Key { .. })
    }

    /// What the action is, by itself, that can not be taken back: a line that ends in a return is sent where a field
    /// sends on return, and a key that deletes with a modifier deletes what is selected, a file in a list of files. A
    /// key that is only a letter, a motion or a bare backspace is text being written, unless something was selected
    /// first: a select-all, or a motion held with shift, and then a key that deletes or that writes over it, in the one
    /// action, takes away what was selected.
    fn risk(&self) -> Option<Risk> {
        match self {
            Action::Press | Action::Click | Action::Scroll { .. } | Action::Wait { .. } => None,
            Action::Type { text } => text.contains(['\n', '\r']).then_some(Risk::Send),
            Action::Key { keys } => {
                let own = keys.iter().filter_map(|key| key_risk(key)).max();
                own.max(self.deletes_what_is_selected(false))
            }
        }
    }

    /// Whether something is still selected after the action, if it was or was not before it: everything, by a
    /// select-all, or the part that a motion held with shift reached. A bare delete in a later request is held against
    /// this, for it would remove what the first selected. Only keys that remove it end it, and the keys that write over
    /// it do, for they go where the keys that selected it went. So does text typed: it is only done once the person has
    /// said yes to it (it asks as a delete does, while something is selected), and then it has taken the place of what
    /// was selected, so what is typed next is text again. A press, a click or a scroll is aimed at the element that the
    /// request names, which is the agent's word and not where the keys went (they go to whatever has the keyboard), so
    /// what it did to one element is not taken to have undone the selection of another. A key that only moves the
    /// cursor is not taken to end it either: a question that was not needed costs a press, and one that was left out
    /// costs the text.
    fn leaves_something_selected(&self, selected: bool) -> bool {
        match self {
            Action::Press | Action::Click | Action::Scroll { .. } | Action::Wait { .. } => selected,
            Action::Type { .. } => false,
            Action::Key { keys } => {
                let mut any = selected;
                for key in keys {
                    if selects(key) {
                        any = true;
                    } else if removes_selection(key) || inserts_text(key) {
                        any = false;
                    }
                }
                any
            }
        }
    }

    /// `Delete` if the action takes away what is selected, and something was selected before it: keys of which one
    /// deletes, cuts or writes over it, after a select-all or a motion held with shift earlier in the same keys or, when
    /// `selected` says so, in a request before; or text typed, when `selected` says so, for it goes where the keyboard
    /// is and takes the place of what is selected there. The text of a typing is not looked at: whatever it says, it
    /// takes the place of what was selected.
    fn deletes_what_is_selected(&self, selected: bool) -> Option<Risk> {
        match self {
            Action::Type { .. } => selected.then_some(Risk::Delete),
            Action::Key { keys } => {
                let mut any = selected;
                for key in keys {
                    if selects(key) {
                        any = true;
                    } else if any && (removes_selection(key) || inserts_text(key)) {
                        return Some(Risk::Delete);
                    }
                }
                None
            }
            Action::Press | Action::Click | Action::Scroll { .. } | Action::Wait { .. } => None,
        }
    }
}

/// The words that a key is held with, written before its name: `cmd-s`, `ctrl+alt-up`.
const KEY_HOLDS: [&str; 10] = ["cmd", "command", "super", "meta", "shift", "ctrl", "control", "alt", "opt", "option"];

/// The names of the keys that are no letter, no digit and no function key. A spelling that is not a name here is not a
/// key of the boundary, so that a word that the guard can not tell is never handed to a host that might read it as a
/// key that sends or deletes.
const KEY_NAMES: &[&str] = &[
    "enter", "return", "tab", "space", "esc", "escape", "backspace", "bs", "delete", "del", "forwarddelete", "help",
    "home", "end", "pageup", "pgup", "pagedown", "pgdn", "up", "down", "left", "right", "equal", "equals", "plus",
    "minus", "dash", "quote", "semicolon", "backslash", "comma", "slash", "period", "dot", "grave", "backtick",
];

/// A key as it is spelled, read: what it is called, and whether it is held with something.
struct Chord {
    name: String,
    held: bool,
    ctrl: bool,
    /// Held with the command key, which a keyboard that has no such key calls super or meta.
    command: bool,
    /// Held with shift, which together with a motion grows a selection.
    shift: bool,
}

/// Reads the spelling of a key, in any case, or says that it is not one of the boundary: the words that it is held with,
/// each followed by `-` or `+`, and then its name. A part that is empty is no spelling (`return-`, `cmd--s`), for a host
/// might drop it and read what is left.
fn chord_of(key: &str) -> Option<Chord> {
    if key.is_empty() || key.len() > MOST_KEY_BYTES || !key.is_ascii() {
        return None;
    }
    let lower = key.to_ascii_lowercase();
    let mut parts: Vec<&str> = lower.split(['-', '+']).collect();
    let name = parts.pop()?;
    if name.is_empty() || parts.iter().any(|hold| !KEY_HOLDS.contains(hold)) {
        return None;
    }
    let letter_or_digit = name.len() == 1 && name.bytes().all(|b| b.is_ascii_alphanumeric());
    let function = name.strip_prefix('f').is_some_and(|number| {
        !number.starts_with('0') && number.parse::<u8>().is_ok_and(|n| (1..=20).contains(&n))
    });
    if !(letter_or_digit || function || KEY_NAMES.contains(&name)) {
        return None;
    }
    let ctrl = parts.iter().any(|hold| matches!(*hold, "ctrl" | "control"));
    let command = parts.iter().any(|hold| matches!(*hold, "cmd" | "command" | "super" | "meta"));
    let shift = parts.contains(&"shift");
    Some(Chord { name: name.to_string(), held: !parts.is_empty(), ctrl, command, shift })
}

/// Whether a key selects everything in what has the keyboard: `a` held with the command key or with control. Control and
/// `a` only move to the start of the line on a Mac, and the guard asks as if they selected: a question that was not
/// needed costs a press, and one that was left out costs what was in the field.
fn selects_all(key: &str) -> bool {
    chord_of(key).is_some_and(|chord| chord.name == "a" && (chord.command || chord.ctrl))
}

/// Whether a key selects a part of what has the keyboard: a motion held with shift (`shift-left`, `alt-shift-right`,
/// `cmd-shift-up`, `shift-end`), which takes in what the cursor passes over, whatever else it is held with. At the
/// start or the end of a field it may take in nothing, and the guard asks as if it did: a question that was not needed
/// costs a press, and one that was left out costs the text. A click held with shift and a drag select as well, but a
/// click of this boundary has nothing held with it and there is no drag, so no request can ask for either.
fn extends_selection(key: &str) -> bool {
    chord_of(key).is_some_and(|chord| {
        chord.shift
            && matches!(
                chord.name.as_str(),
                "left" | "right" | "up" | "down" | "home" | "end" | "pageup" | "pgup" | "pagedown" | "pgdn"
            )
    })
}

/// Whether a key leaves something selected in what has the keyboard, all of it or a part.
fn selects(key: &str) -> bool {
    selects_all(key) || extends_selection(key)
}

/// Whether a key removes what is selected, whatever it is held with: the keys that delete, and cut, which is `x` held
/// with the command key or with control. A text field of a Mac has three more that delete, and a key that is spelled as
/// one of them is one whatever else it is held with: `h` held with control (the key behind the cursor, as Backspace),
/// `d` (the key in front of it, as Delete) and `k` (all that is left of the line). They are read in every spelling that
/// the boundary takes (`ctrl-h`, `Control+D`, `ctrl-shift-k`), for a host does not tell an alias from the key it is for.
fn removes_selection(key: &str) -> bool {
    chord_of(key).is_some_and(|chord| {
        matches!(chord.name.as_str(), "backspace" | "bs" | "delete" | "del" | "forwarddelete")
            || (chord.name == "x" && (chord.command || chord.ctrl))
            || (chord.ctrl && matches!(chord.name.as_str(), "h" | "d" | "k"))
    })
}

/// Whether a key puts something where the cursor is, and so takes the place of what is selected: a letter, a digit, a
/// space, a mark, a return or a tab, whatever else it is held with but the command key or control, and `v` held with
/// either, which pastes, and `y` held with control, which puts back what `k` took out. A key that only moves, or that
/// is another command (`cmd-c`, `cmd-s`), puts nothing there. A tab that only moves on to the next field is read as
/// writing: a question that was not needed costs a press, and one that was left out costs the text.
fn inserts_text(key: &str) -> bool {
    chord_of(key).is_some_and(|chord| {
        if chord.command || chord.ctrl {
            return chord.name == "v" || (chord.ctrl && chord.name == "y");
        }
        let letter_or_digit = chord.name.len() == 1 && chord.name.bytes().all(|b| b.is_ascii_alphanumeric());
        letter_or_digit
            || matches!(
                chord.name.as_str(),
                "space" | "enter" | "return" | "tab" | "equal" | "equals" | "plus" | "minus" | "dash" | "quote"
                    | "semicolon" | "backslash" | "comma" | "slash" | "period" | "dot" | "grave" | "backtick"
            )
    })
}

/// The risk of one key, by its spelling: `cmd-return`, `ctrl-j`, `alt-delete`. The delete key deletes a file where a
/// list of files has the keyboard, so it asks whatever it is held with; the key behind the cursor is text that is being
/// written until it is held with something.
fn key_risk(key: &str) -> Option<Risk> {
    let chord = chord_of(key)?;
    match chord.name.as_str() {
        "enter" | "return" => Some(Risk::Send),
        "m" | "j" if chord.ctrl => Some(Risk::Send),
        "delete" | "del" | "forwarddelete" => Some(Risk::Delete),
        "backspace" | "bs" if chord.held => Some(Risk::Delete),
        _ => None,
    }
}

/// Whether text may be typed: some, not too much, and no control character but the three that a line of text has. A
/// control character typed into a terminal is a key of its own (an interrupt, an escape sequence), and is not text.
fn is_typeable(text: &str) -> bool {
    !text.is_empty()
        && text.chars().count() <= MOST_TYPED_CHARS
        && text.chars().all(|c| !c.is_control() || matches!(c, '\n' | '\r' | '\t'))
}

/// A proposal describes one chord. Do not interpret a sequence of keys as modifiers.
pub fn reviewed_chord(parts: &[String]) -> Option<String> {
    if !(1..=2).contains(&parts.len()) || parts.iter().any(|s| s.len() > 12 || !s.is_ascii()) { return None }
    let lower: Vec<_> = parts.iter().map(|s| s.to_ascii_lowercase()).collect();
    let key = lower.last()?.as_str();
    if let [modifier, _] = lower.as_slice() {
        let modifier = match modifier.as_str() {
            "cmd" | "command" => "cmd",
            "ctrl" | "control" => "ctrl",
            _ => return None,
        };
        return matches!(key, "c" | "v" | "z" | "s" | "f").then(|| format!("{modifier}+{key}"))
    }
    Some(match key {
        "return" => "enter",
        "esc" => "escape",
        "arrowleft" => "left",
        "arrowright" => "right",
        "arrowdown" => "down",
        "arrowup" => "up",
        "enter" | "tab" | "escape" | "left" | "right" | "up" | "down" | "delete" | "backspace" => key,
        _ => return None,
    }.into())
}

pub fn canonical_key(key: &str) -> bool {
    key.len() <= MOST_KEY_BYTES && reviewed_chord(&key.split('+').map(str::to_owned).collect::<Vec<_>>()).as_deref() == Some(key)
}

/// Whether a word is a spelling of a key of the boundary: `cmd-s`, `ctrl-alt-up`, `f5`.
fn is_key(key: &str) -> bool {
    let key_alt = key.to_ascii_lowercase().split(['-', '+']).any(|s| matches!(s, "alt" | "opt" | "option"));
    chord_of(key).is_some_and(|key| {
        !(key.command && matches!(key.name.as_str(), "q" | "tab" | "space" | "w")
            || key.held && key.name == "f4"
            || key.ctrl && key.held && matches!(key.name.as_str(), "delete" | "del" | "forwarddelete") && key_alt)
    })
}

/// Whether a word may be an id: opaque, short, printable and ASCII, so that no two ids look alike and none can hide
/// what it says (a space, a zero-width character, a letter of another alphabet that looks like a Latin one).
fn is_id(text: &str) -> bool {
    !text.is_empty() && text.len() <= MOST_ID_BYTES && text.bytes().all(|b| b.is_ascii_graphic())
}

/// A selector says where in a window to look. It is a word, a number or an object, and small.
fn selector_of(value: &Value) -> Option<Value> {
    let fine = match value {
        Value::String(word) => !word.is_empty(),
        Value::Number(number) => number.as_u64().is_some(),
        Value::Object(object) => !object.is_empty(),
        _ => false,
    };
    let small = || nests_within(value, MOST_SELECTOR_DEPTH) && value.to_string().len() <= MOST_SELECTOR_BYTES;
    (fine && small()).then(|| value.clone())
}

/// Whether a value nests no deeper than `depth` levels of objects and lists. It stops looking at that depth, so that a
/// value that was built far deeper than any text can be is not followed down.
fn nests_within(value: &Value, depth: usize) -> bool {
    match value {
        Value::Object(object) => depth > 0 && object.values().all(|inner| nests_within(inner, depth - 1)),
        Value::Array(list) => depth > 0 && list.iter().all(|inner| nests_within(inner, depth - 1)),
        _ => true,
    }
}

fn looks_like_authority(key: &str) -> bool {
    let key = key.to_ascii_lowercase();
    AUTHORITY_WORDS.iter().any(|word| key.contains(word))
}

/// What an agent asked for, once it has been read as exactly what version 1 says and nothing else. Reading it is not
/// believing it: every id is still only a claim, and the ones that an operation does not need are read and let go.
#[derive(Clone, PartialEq, Eq)]
pub struct Request {
    op: Op,
    thread: String,
    lease: Option<String>,
    window: Option<String>,
    generation: Option<String>,
    frame: Option<String>,
    selector: Option<Value>,
    action: Option<Action>,
    scope: Scope,
}

impl Request {
    /// Reads the object of the boundary, or says why it is refused.
    pub fn parse(value: &Value) -> Result<Request, Reason> {
        let object = value.as_object().ok_or(Reason::BadRequest)?;
        if object.get("v").and_then(Value::as_u64) != Some(BOUNDARY_VERSION) {
            return Err(Reason::UnknownVersion);
        }
        if let Some(key) = object.keys().find(|key| !KEYS.contains(&key.as_str())) {
            return Err(if looks_like_authority(key) { Reason::ForgedAuthority } else { Reason::UnknownKey });
        }
        let op = match object.get("op") {
            Some(Value::String(word)) => Op::named(word).ok_or(Reason::UnknownOp)?,
            _ => return Err(Reason::UnknownOp),
        };
        let scope = match object.get("scope") {
            None => Scope::Window,
            Some(Value::String(word)) if word == "window" => Scope::Window,
            Some(Value::String(word)) if word == "display" => Scope::Display,
            Some(_) => return Err(Reason::Bad(Field::Scope)),
        };
        let thread = id_of(object, "thread", Field::Thread)?.ok_or(Reason::Missing(Field::Thread))?;
        let lease = id_of(object, "lease", Field::Lease)?;
        let window = id_of(object, "window", Field::Window)?;
        let generation = id_of(object, "generation", Field::Generation)?;
        let frame = id_of(object, "frame", Field::Frame)?;
        let selector = match object.get("selector") {
            None => None,
            Some(value) => Some(selector_of(value).ok_or(Reason::Bad(Field::Selector))?),
        };
        let action = match object.get("action") {
            None => None,
            Some(value) => Some(Action::parse(value)?),
        };
        let request = Request { op, thread, lease, window, generation, frame, selector, action, scope };
        request.complete()?;
        Ok(request)
    }

    /// Whether the request has what its operation needs, and nothing that its operation has no use for: an action in a
    /// request that only looks is an agent that thinks it is working, and is told so.
    fn complete(&self) -> Result<(), Reason> {
        let window_scope = self.scope == Scope::Window;
        let needs = |present: bool, field: Field| if present { Ok(()) } else { Err(Reason::Missing(field)) };
        match self.op {
            Op::Preview => needs(!window_scope || self.window.is_some(), Field::Window)?,
            Op::Show => {
                needs(self.selector.is_some(), Field::Selector)?;
                if window_scope {
                    needs(self.window.is_some(), Field::Window)?;
                    needs(self.generation.is_some(), Field::Generation)?;
                    needs(self.frame.is_some(), Field::Frame)?;
                }
            }
            Op::Act | Op::Replay => {
                needs(self.lease.is_some(), Field::Lease)?;
                needs(self.window.is_some(), Field::Window)?;
                needs(self.generation.is_some(), Field::Generation)?;
                needs(self.frame.is_some(), Field::Frame)?;
                needs(self.selector.is_some(), Field::Selector)?;
                needs(self.action.is_some(), Field::Action)?;
            }
            Op::Pause | Op::Stop => needs(self.lease.is_some(), Field::Lease)?,
            Op::Resume => {
                needs(self.lease.is_some(), Field::Lease)?;
                needs(self.window.is_some(), Field::Window)?;
                needs(self.generation.is_some(), Field::Generation)?;
                needs(self.frame.is_some(), Field::Frame)?;
            }
        }
        let works = matches!(self.op, Op::Act | Op::Replay);
        if self.action.is_some() && !works {
            return Err(Reason::Bad(Field::Action));
        }
        if self.selector.is_some() && matches!(self.op, Op::Pause | Op::Stop | Op::Resume) {
            return Err(Reason::Bad(Field::Selector));
        }
        Ok(())
    }

    pub fn op(&self) -> Op {
        self.op
    }

    /// The Thread that the request says it is of: a claim.
    pub fn thread(&self) -> &str {
        &self.thread
    }

    pub fn window(&self) -> Option<&str> {
        self.window.as_deref()
    }

    pub fn scope(&self) -> Scope {
        self.scope
    }

    /// Where in the window the request points: what the host looks up to tell the guard what is there.
    pub fn selector(&self) -> Option<&Value> {
        self.selector.as_ref()
    }

    pub fn action(&self) -> Option<&Action> {
        self.action.as_ref()
    }
}

/// An id of the request, or `None` where it is not there, or an error where it is there and is not an id.
fn id_of(object: &Map<String, Value>, key: &str, field: Field) -> Result<Option<String>, Reason> {
    match object.get(key) {
        None => Ok(None),
        Some(Value::String(text)) if is_id(text) => Ok(Some(text.clone())),
        Some(_) => Err(Reason::Bad(field)),
    }
}

/// A lease is a word that opens a window, so a log of a request does not carry it.
impl fmt::Debug for Request {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_struct("Request")
            .field("op", &self.op)
            .field("thread", &self.thread)
            .field("lease", &self.lease.as_ref().map(|_| "..."))
            .field("window", &self.window)
            .field("generation", &self.generation)
            .field("frame", &self.frame)
            .field("selector", &self.selector)
            .field("action", &self.action)
            .field("scope", &self.scope)
            .finish()
    }
}

// ---- the host: what is true ----------------------------------------------------------------------------------------

/// What the host sees of one window. The generation and the frame are the host's own counters of what the window
/// shows, and they are opaque here: the guard only asks whether the one that a request carries is the one that the
/// host holds now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowFacts {
    /// The id of the window. A request that names another is about another window.
    pub id: String,
    /// Which run of which app the window belongs to: it differs from one run of an app to the next.
    pub identity: String,
    /// Changes whenever the elements of the window change.
    pub generation: String,
    /// Changes whenever the picture of the window is taken again.
    pub frame: String,
    /// Whether the window is the one in front, which a person looks at.
    pub foreground: bool,
    /// Whether the window is a prompt of the system or of an app that asks to allow something: anything done in it is a
    /// permission that is given.
    pub prompt: bool,
    /// Whether the window is one of this app's own: its approvals, its settings, its chats. They are the person's
    /// controls, and an agent is never to look at them or work in them.
    pub own: bool,
    /// Whether the window is one that holds secrets, such as a sign-in or an authorization sheet.
    pub protected: bool,
}

/// What the host found where a selector points, which is the element that the action is for. For an action that types
/// or presses keys it is the element that will have the keyboard.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Lookup {
    /// Nothing, or the host did not look. The default, so that a host that says nothing says no.
    #[default]
    Nothing,
    One(Target),
    /// More than one thing: how many.
    Several(usize),
}

/// The one element that a selector found. It has no default: a host says every part of it, so that a part that it
/// forgets does not come out as the safe one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    /// What the host knows of the element that can not be taken back, from its role, its label or where it is: a button
    /// that sends, a button that deletes, a button that allows.
    pub risk: Option<Risk>,
    /// Whether the element takes in a secret: a password field, a code that is sent to a person, a card number.
    pub protected: bool,
    /// Whether what the action does would reach the element: it is on the screen, and nothing is in front of the point
    /// that is clicked.
    pub reachable: bool,
}

impl Target {
    /// An element in plain sight that takes in nothing secret and can be taken back.
    pub fn plain() -> Target {
        Target { risk: None, protected: false, reachable: true }
    }
}

/// What the trusted host knows at the moment of a request. It is never read out of a request, and its default says the
/// least: no Thread, no window, nothing found, and a caller that only prepares.
#[derive(Clone, Debug, Default)]
pub struct Facts {
    /// Who is asking, by the way the request came in.
    pub caller: Caller,
    /// The Thread that the connection of the request belongs to.
    pub thread: Option<String>,
    /// The Thread that the person has open.
    pub selected: Option<String>,
    /// The window that the request names, as the host sees it now; none if the host does not see it.
    pub window: Option<WindowFacts>,
    /// What the selector of the request found in that window.
    pub lookup: Lookup,
    /// Whether the keyboard is in protected input, which the system turns on while a secret is typed: whatever is typed
    /// goes to a field that is not told of.
    pub protected_input: bool,
}

// ---- the answer ---------------------------------------------------------------------------------------------------

/// The word to carry out one request that was allowed. It cannot be copied or made up: it is what `Guard::decide` hands
/// back, and it holds the request as it was read, so that what is done is what was allowed. It is not yet the right to
/// do it: that is what `Guard::execute` gives, once everything has been checked again.
#[derive(Debug)]
pub struct Permit {
    /// Kept on the heap so that a verdict is no bigger than the permit's few words.
    request: Box<Request>,
    /// The guard that gave it. Another guard, such as one made after the first was lost, has never heard of it.
    guard: Arc<()>,
    /// The flush count when it was given: a flush since then makes it void.
    epoch: u64,
    /// When it was given.
    at: Millis,
}

impl Permit {
    pub fn request(&self) -> &Request {
        &self.request
    }

    pub fn op(&self) -> Op {
        self.request.op
    }
}

/// The right to do one thing, and only that: what `Guard::execute` gives for a permit whose conditions still hold at
/// the moment of the doing. The host does what `request` says and then lets this go; it cannot be copied. A host that
/// did all of it says so with `Guard::delivered`, and a `Cleared` that is let go of without that says nothing: what the
/// guard noted of a selection when it cleared the keys then stays, for it does not know that they were done.
#[derive(Debug)]
pub struct Cleared {
    request: Request,
    /// The note of a selection that these keys end, to be taken away when they are delivered.
    release: Option<Release>,
}

impl Cleared {
    pub fn request(&self) -> &Request {
        &self.request
    }

    pub fn op(&self) -> Op {
        self.request.op
    }
}

/// What the host's word that a cleared step was delivered takes away: the note of the selection that the step ends, and
/// nothing else.
#[derive(Debug)]
struct Release {
    /// The guard that noted the selection: another one has never heard of this window.
    guard: Arc<()>,
    /// Which step it is, so that a word that comes late takes away only the note that its own step waited to end.
    id: u64,
    window: String,
    run: String,
}

/// What the guard says of a request.
#[derive(Debug)]
pub enum Verdict {
    Allow(Permit),
    Deny(Reason),
}

impl Verdict {
    pub fn is_allowed(&self) -> bool {
        matches!(self, Verdict::Allow(_))
    }

    /// The answer of the boundary: `ok` and the word of the reason, and nothing that the agent could use to learn what
    /// the host holds.
    pub fn to_json(&self) -> Value {
        match self {
            Verdict::Allow(_) => json!({ "ok": true, "reason": "allowed" }),
            Verdict::Deny(reason) => json!({ "ok": false, "reason": reason.code() }),
        }
    }
}

// ---- the lease: what a person's yes gives ---------------------------------------------------------------------------

/// What a person's yes on the screen gives to an agent: the right to work in ONE window, for a Thread, for a while.
/// Only the host makes one, after it has seen the person say yes. Nothing that a request says can make one.
#[derive(Clone)]
pub struct Grant {
    /// The word that opens the lease. The host makes it new each time, and tells it to the agent of the Thread alone.
    pub lease: String,
    /// The Thread that holds the lease.
    pub thread: String,
    /// The window of the lease. A request for another window is refused.
    pub window: String,
    /// What the host knows of the app of the window beyond its id, which tells one run of it from another.
    pub identity: String,
    /// How long the lease lasts, from the moment that the person said yes, and never longer than `MOST_LEASE_MS`.
    pub ttl: Millis,
    /// When the person said yes, on the host's steady clock: no earlier than `GRANT_FRESH_MS` before the grant is
    /// given, and not later than it. A grant that is kept and given again later is too old, and one that came from the
    /// clock of an earlier start of the computer is in the future.
    pub clicked_at: Millis,
    /// Where the person said yes.
    pub channel: Channel,
    /// Who the lease is for. A bot is never given one.
    pub caller: Caller,
}

/// A lease is a word that opens a window, so a log of a grant does not carry it.
impl fmt::Debug for Grant {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_struct("Grant")
            .field("lease", &"...")
            .field("thread", &self.thread)
            .field("window", &self.window)
            .field("identity", &self.identity)
            .field("ttl", &self.ttl)
            .field("clicked_at", &self.clicked_at)
            .field("channel", &self.channel)
            .field("caller", &self.caller)
            .finish()
    }
}

/// The one lease that is held.
struct Lease {
    id: String,
    thread: String,
    window: String,
    identity: String,
    expires_at: Millis,
    /// The native controller alone can lift this hold after checking the window.
    controller_paused: bool,
    block_risk: bool,
    /// Set while the lease is held still: nothing is done under it until it goes on.
    hold: Option<Hold>,
}

/// A lease that is held still, and why.
struct Hold {
    cause: Cause,
    /// When the latest thing happened that held it still. The quiet that work needs before it goes on counts from here.
    since: Millis,
    /// Whether a question that was put to the person is still open.
    asked: bool,
}

impl Hold {
    /// Whether work may go on from this hold at `now`: nothing is open, and it has been quiet long enough. Whoever
    /// asked for a pause may go on at once.
    fn lets_go(&self, now: Millis) -> Result<(), Reason> {
        if self.asked {
            return Err(Reason::AwaitingAnswer);
        }
        if self.cause != Cause::Agent && now < self.since.saturating_add(RESUME_QUIET_MS) {
            return Err(Reason::TooSoon);
        }
        Ok(())
    }
}

/// A lease that has ended, and how.
struct Retired {
    lease: String,
    thread: String,
    why: Reason,
}

/// A question that waits for the person: what they are asked to allow.
struct Ask {
    id: u64,
    risk: Risk,
    request: Request,
    expires_at: Millis,
}

/// A yes that the person gave on the screen, for this one thing, to be used once.
struct Approved {
    risk: Risk,
    request: Request,
    expires_at: Millis,
}

/// A no that the person gave, to be said again to the same thing if it is asked again soon.
struct Refused {
    request: Request,
    until: Millis,
}

/// What a window shows the person to ask whether to allow it. It does not carry the word of the lease.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pending {
    /// The number of the question, which the host gives back with the person's answer.
    pub id: u64,
    pub risk: Risk,
    pub thread: String,
    pub window: String,
    pub expires_at: Millis,
    pub action: Action,
    pub selector: Value,
}

/// Who holds the lease and until when, for a window to show the person. It does not carry the word of the lease.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Holder {
    pub thread: String,
    pub window: String,
    pub expires_at: Millis,
    /// Why the lease is held still, if it is.
    pub paused: Option<Cause>,
}

/// Whether two words are the same, in a time that depends on how long they are and not on where they differ.
fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let mut diff = a.len() ^ b.len();
    for at in 0..a.len().max(b.len()) {
        diff |= usize::from(a.get(at).copied().unwrap_or(0) ^ b.get(at).copied().unwrap_or(0));
    }
    diff == 0
}

/// The window that a request names, as the host sees it: none for a request about a display, and an error if it is about
/// a window and the host does not see that one.
fn window_of<'a>(request: &Request, facts: &'a Facts) -> Result<Option<&'a WindowFacts>, Reason> {
    match (request.scope, request.window.as_deref()) {
        (Scope::Window, Some(id)) => match facts.window.as_ref() {
            Some(seen) if seen.id == id => Ok(Some(seen)),
            _ => Err(Reason::WindowGone),
        },
        _ => Ok(None),
    }
}

/// Whether a window may be looked at or worked in at all: not the person's own controls, which an agent that could
/// click them could answer its own questions with, and not a window that holds secrets.
fn off_limits(seen: &WindowFacts) -> Result<(), Reason> {
    if seen.own {
        return Err(Reason::OwnWindow);
    }
    if seen.protected {
        return Err(Reason::ProtectedInput);
    }
    Ok(())
}

/// The one element that the selector found, or why there is not one: nothing, or more than one, in which case no one of
/// them is the one that was meant.
fn one_target(facts: &Facts) -> Result<&Target, Reason> {
    match &facts.lookup {
        Lookup::Nothing => Err(Reason::TargetNotFound),
        Lookup::Several(_) => Err(Reason::AmbiguousTarget),
        Lookup::One(target) => Ok(target),
    }
}

/// Whether an element may be pointed at or acted on: it takes in no secret, and the action would reach it.
fn usable(target: &Target) -> Result<(), Reason> {
    if target.protected {
        return Err(Reason::ProtectedInput);
    }
    if !target.reachable {
        return Err(Reason::TargetCovered);
    }
    Ok(())
}

/// Whether what the request saw of the window is what the window shows now. A request made of an old picture is
/// not done in a new one: an element that was at one place may be at another, or be another.
fn fresh(request: &Request, seen: &WindowFacts) -> Result<(), Reason> {
    if request.generation.as_deref() != Some(seen.generation.as_str()) {
        return Err(Reason::StaleGeneration);
    }
    if request.frame.as_deref() != Some(seen.frame.as_str()) {
        return Err(Reason::StaleFrame);
    }
    Ok(())
}

// ---- the guard ----------------------------------------------------------------------------------------------------

/// A window (with the run of its app) where something was selected by keys.
struct Note {
    window: String,
    run: String,
    /// The latest cleared step that ends this selection, while the host has not said that it was delivered. A note that
    /// waits for such a word stays as it is: a step that was cleared is not a step that was done.
    release: Option<u64>,
}

/// The memory of the policy: what it has been told by the host and nothing that came out of a request. It is in memory
/// only, and a new one is empty: a lease is never kept across a restart.
#[derive(Default)]
pub struct Guard {
    /// Tells this guard from every other one that there is or was: each has its own, and a permit carries the one of the
    /// guard that gave it.
    token: Arc<()>,
    /// Goes up whenever what was allowed before no longer counts.
    epoch: u64,
    /// The latest time that the host has told.
    last_now: Millis,
    /// The lease that is held, if one is. There is never more than one.
    lease: Option<Lease>,
    /// The leases that ended, the oldest first.
    retired: VecDeque<Retired>,
    /// The Threads and the runs of apps that something was done in, the oldest first.
    acted: VecDeque<(String, String)>,
    /// The windows (each with the run of its app) where something was selected by keys, everything or a part of it, and
    /// no key has removed it since, the oldest first: a delete there, or text written over it, in a request of its own,
    /// takes away what was selected, so it asks as a delete does. It outlives a lease, for the selection is the window's
    /// and not the lease's, and what is done in another window leaves it as it is. Only the host's word that the keys that
    /// end it were delivered takes a note away (`delivered`).
    selected: VecDeque<Note>,
    /// The number of the latest step that was cleared to end a selection.
    releases: u64,
    /// When Escape was last pressed, if the press can still be the first of two.
    last_escape: Option<Millis>,
    /// The number of the latest question to the person.
    asks: u64,
    /// The question that waits for the person, if one does.
    pending: Option<Ask>,
    /// The person's yes that waits to be used, if there is one.
    approved: Option<Approved>,
    /// The person's latest no.
    refused: Option<Refused>,
}

/// What is held is told in words that carry no lease.
impl fmt::Debug for Guard {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_struct("Guard")
            .field("epoch", &self.epoch)
            .field("last_now", &self.last_now)
            .field("held", &self.lease.as_ref().map(|lease| (&lease.thread, &lease.window, lease.expires_at)))
            .field("retired", &self.retired.len())
            .finish()
    }
}

impl Guard {
    pub fn new() -> Guard {
        Guard::default()
    }

    /// Takes what the host says a person has given. The host calls this when the person has said yes on the screen, and
    /// at no other time. One lease at a time: while it is held, a second is refused, whoever asks.
    pub fn grant(&mut self, grant: Grant, now: Millis) -> Result<(), Reason> {
        self.grant_with_risk_block(grant, now, false)
    }

    pub(in crate::screen) fn grant_with_risk_block(&mut self, grant: Grant, now: Millis, block_risk: bool) -> Result<(), Reason> {
        self.tick(now)?;
        self.expire(now);
        if grant.channel != Channel::Screen {
            return Err(Reason::NotOnScreen);
        }
        if grant.caller != Caller::Agent {
            return Err(Reason::BotPreparesOnly);
        }
        let whole = [&grant.lease, &grant.thread, &grant.window, &grant.identity].into_iter().all(|id| is_id(id));
        if !whole || grant.ttl == 0 {
            return Err(Reason::BadGrant);
        }
        // A yes is given as it is said. One that is older was kept, and one that is yet to come is from another clock:
        // neither is the person saying yes now.
        if grant.clicked_at > now || now - grant.clicked_at > GRANT_FRESH_MS {
            return Err(Reason::GrantStale);
        }
        if self.lease.is_some() {
            return Err(Reason::LeaseBusy);
        }
        if self.retired.iter().any(|old| same(&old.lease, &grant.lease)) {
            return Err(Reason::LeaseRetired);
        }
        #[cfg(windows)]
        controls::bind_windows(&grant.window, &grant.lease);
        self.lease = Some(Lease {
            id: grant.lease,
            thread: grant.thread,
            window: grant.window,
            identity: grant.identity,
            expires_at: grant.clicked_at.saturating_add(grant.ttl.min(MOST_LEASE_MS)),
            hold: None,
            controller_paused: false,
            block_risk,
        });
        self.last_escape = None;
        self.flush();
        Ok(())
    }

    /// Mirror a temporary hold on this exact controller lease. No new grant,
    /// expiry extension, replay allowance or approval survives a transition.
    pub(in crate::screen) fn controller_pause(&mut self, thread: &str, id: &str, paused: bool) {
        let Some(lease) = self.lease.as_mut().filter(|l| l.thread == thread && l.id == id) else { return };
        lease.controller_paused = paused;
        self.flush();
    }

    /// Who holds the lease at `now`, for a window to show.
    pub fn holder(&self, now: Millis) -> Option<Holder> {
        let lease = self.lease.as_ref().filter(|lease| now < lease.expires_at)?;
        Some(Holder {
            thread: lease.thread.clone(),
            window: lease.window.clone(),
            expires_at: lease.expires_at,
            paused: lease.hold.as_ref().map(|hold| hold.cause),
        })
    }

    /// A physical takeover, a change of owner or a lock ends control. Only a
    /// temporary interruption can be resumed under the same grant.
    /// What makes less possible is taken whatever the clock says: a time that went back is taken as the latest.
    pub fn event(&mut self, event: HostEvent, now: Millis) {
        let now = now.max(self.last_now);
        self.last_now = now;
        self.expire(now);
        match event {
            HostEvent::Answered => {
                if let Some(hold) = self.lease.as_mut().and_then(|lease| lease.hold.as_mut()) {
                    hold.asked = false;
                    hold.since = now;
                }
            }
            HostEvent::Escape => {
                if self.last_escape.is_some_and(|before| now.saturating_sub(before) <= DOUBLE_ESCAPE_MS) {
                    self.last_escape = None;
                    self.end(Reason::LeaseRevoked);
                    return;
                }
                self.last_escape = Some(now);
                self.hold_still(Cause::Escape, now);
            }
            HostEvent::Voice => self.hold_still(Cause::Voice, now),
            HostEvent::Clarify => self.hold_still(Cause::Clarify, now),
            HostEvent::Manual | HostEvent::Foreground | HostEvent::ThreadChanged
            | HostEvent::Locked | HostEvent::AccessLost => {
                self.end(Reason::LeaseRevoked);
                return;
            }
        }
        self.flush();
    }

    /// Holds the lease still, if there is one. A question that is open stays open.
    fn hold_still(&mut self, cause: Cause, now: Millis) {
        let Some(lease) = self.lease.as_mut() else { return };
        let asked = cause == Cause::Clarify || lease.hold.as_ref().is_some_and(|hold| hold.asked);
        lease.hold = Some(Hold { cause, since: now, asked });
    }

    /// Makes what was allowed before not count: a permit that was given at an earlier count is void.
    fn flush(&mut self) {
        self.epoch = self.epoch.saturating_add(1);
        self.pending = None;
        self.approved = None;
    }

    /// What a window shows the person to ask whether to allow it: the thing that waits for a yes, or none. The
    /// question is asked by a request that can not be taken back, and it is the same question while it is asked again.
    pub fn pending(&self, now: Millis) -> Option<Pending> {
        let ask = self.pending.as_ref().filter(|ask| now < ask.expires_at)?;
        Some(Pending {
            id: ask.id,
            risk: ask.risk,
            thread: ask.request.thread.clone(),
            window: ask.request.window.clone()?,
            expires_at: ask.expires_at,
            action: ask.request.action.clone()?,
            selector: ask.request.selector.clone()?,
        })
    }

    /// Takes the person's yes to the question with that number. The host calls this when the person has clicked yes on
    /// the screen, and at no other time. The yes is for that question and nothing else, it is good for a moment, and it
    /// is used up by the first thing that is done with it.
    pub fn approve(&mut self, ask: u64, channel: Channel, now: Millis) -> Result<(), Reason> {
        self.tick(now)?;
        self.expire(now);
        if channel != Channel::Screen {
            return Err(Reason::NotOnScreen);
        }
        match self.pending.take() {
            Some(open) if open.id == ask => {
                if now >= open.expires_at {
                    return Err(Reason::AskExpired);
                }
                self.refused = None;
                self.approved = Some(Approved {
                    risk: open.risk,
                    request: open.request,
                    expires_at: now.saturating_add(APPROVAL_MS),
                });
                Ok(())
            }
            other => {
                self.pending = other;
                Err(Reason::NoAsk)
            }
        }
    }

    /// Takes the person's no to the question with that number. The same thing is not asked of them again for a while.
    pub fn dismiss(&mut self, ask: u64, now: Millis) {
        let now = now.max(self.last_now);
        self.last_now = now;
        if self.pending.as_ref().is_some_and(|open| open.id == ask) {
            let until = now.saturating_add(REFUSED_MS);
            self.refused = self.pending.take().map(|open| Refused { request: open.request, until });
        }
    }

    /// Whether the person has said yes to this thing, a moment ago, and the yes has not been used.
    fn is_approved(&self, request: &Request, risk: Risk, now: Millis) -> bool {
        let yes = self.approved.as_ref();
        yes.is_some_and(|yes| yes.risk == risk && yes.request == *request && now < yes.expires_at)
    }

    /// Puts the question to the person. Asked again while it waits it is the same question, with the same number, so
    /// that a yes to what they saw is a yes to what is asked now.
    fn ask(&mut self, request: &Request, risk: Risk, now: Millis) {
        let open = self.pending.as_ref();
        if open.is_some_and(|ask| ask.risk == risk && ask.request == *request && now < ask.expires_at) {
            return;
        }
        self.asks = self.asks.saturating_add(1);
        let expires_at = now.saturating_add(ASK_MS);
        self.pending = Some(Ask { id: self.asks, risk, request: request.clone(), expires_at });
    }

    /// Asks whether a request may go on. The request is the agent's; `facts` and `now` are the host's.
    pub fn decide(&mut self, request: &Value, facts: &Facts, now: Millis) -> Verdict {
        match self.admit(request, facts, now) {
            Ok(permit) => Verdict::Allow(permit),
            Err(reason) => Verdict::Deny(reason),
        }
    }

    fn admit(&mut self, request: &Value, facts: &Facts, now: Millis) -> Result<Permit, Reason> {
        self.tick(now)?;
        let request = Request::parse(request)?;
        self.expire(now);
        if let Some(risk) = self.check_control(&request, facts, now, false)? {
            if self.refused.as_ref().is_some_and(|no| no.request == request && now < no.until) {
                return Err(Reason::AskRefused);
            }
            if !self.is_approved(&request, risk, now) {
                self.ask(&request, risk, now);
                return Err(Reason::ApprovalNeeded);
            }
        }
        match request.op {
            Op::Stop => self.end(Reason::LeaseEnded),
            Op::Pause => {
                // A lease that is held still already is held for what held it, and a pause does not change that.
                if self.lease.as_ref().is_some_and(|lease| lease.hold.is_none()) {
                    self.hold_still(Cause::Agent, now);
                }
                self.flush();
            }
            Op::Resume => {
                if let Some(lease) = self.lease.as_mut() {
                    lease.hold = None;
                }
                self.flush();
            }
            Op::Preview | Op::Show | Op::Act | Op::Replay => {}
        }
        Ok(Permit { request: Box::new(request), guard: Arc::clone(&self.token), epoch: self.epoch, at: now })
    }

    /// Asks again, at the moment of the doing, whether what was allowed may be done. Every condition of `decide` is
    /// checked against what the host sees now, and so are the flush count and the age of the permit, because between
    /// the answer and the doing a person may have touched the keyboard, the window may have changed, the lease may
    /// have run out. A permit is spent by being used, whatever comes of it.
    pub fn execute(&mut self, permit: Permit, facts: &Facts, now: Millis) -> Result<Cleared, Reason> {
        self.tick(now)?;
        self.expire(now);
        let Permit { request, guard, epoch, at } = permit;
        if !Arc::ptr_eq(&guard, &self.token) {
            return Err(Reason::Flushed);
        }
        if now.saturating_sub(at) > MOST_PERMIT_MS {
            return Err(Reason::PermitOld);
        }
        // A superseded permit can still explain its refusal, but its snapshot
        // cannot revoke the next turn. Resume already lifted the hold at admission.
        let risk = if matches!(request.op, Op::Stop | Op::Pause) {
            None
        } else if epoch != self.epoch {
            if request.op == Op::Resume {
                return Err(Reason::Flushed);
            }
            self.gate(&request, facts, now, false)?
        } else {
            self.check_control(&request, facts, now, request.op == Op::Resume).inspect_err(|_| {
                // A failed live check invalidates queued input even if focus returns.
                if epoch == self.epoch && matches!(request.op, Op::Act | Op::Replay | Op::Resume) {
                    if request.op == Op::Resume {
                        self.hold_still(Cause::Agent, now);
                    }
                    self.flush();
                }
            })?
        };
        if let Some(risk) = risk
            && !self.is_approved(&request, risk, now)
        {
            return Err(Reason::ApprovalNeeded);
        }
        if epoch != self.epoch {
            return Err(Reason::Flushed);
        }
        // Even a plain click can move keyboard focus without changing the frame.
        // Another input needs its own decision against the resulting window.
        if matches!(request.op, Op::Act | Op::Replay) {
            self.flush();
        }
        if request.op == Op::Act {
            self.remember_acted(&request, facts);
        }
        let release = if matches!(request.op, Op::Act | Op::Replay) { self.remember_selection(&request) } else { None };
        Ok(Cleared { request: *request, release })
    }

    /// Takes the host's word that everything of a step that `execute` cleared was delivered, which is what takes away the
    /// note of a selection that the step ends. Nothing else does: the guard clears a step before the host has done it, and
    /// a step that failed, was dropped when the person took over, or was never answered for has ended nothing, so the note
    /// stays and what follows asks again. The note that is taken away is only the one that this step waited to end: a
    /// word that comes after a later step has left the window selected again, or has waited to end the note itself,
    /// leaves it as it is. It spends no yes and grants nothing: the yes that the step used is used up either way.
    pub fn delivered(&mut self, cleared: Cleared) {
        let Some(Release { guard, id, window, run }) = cleared.release else { return };
        if !Arc::ptr_eq(&guard, &self.token) {
            return;
        }
        self.selected.retain(|note| !(note.window == window && note.run == run && note.release == Some(id)));
    }

    /// A host observation of lost ownership ends control even on the first check of
    /// the next step. Only the authenticated holder asking about its own window can
    /// supply that observation. A stale frame or changed element just needs a new look.
    fn check_control(&mut self, request: &Request, facts: &Facts, now: Millis, resuming: bool) -> Result<Option<Risk>, Reason> {
        let result = self.gate(request, facts, now, resuming);
        let lost = match result {
            Err(Reason::ThreadNotSelected | Reason::WindowGone | Reason::AppChanged | Reason::NotForeground | Reason::OwnWindow) => true,
            // A secret field blocks input locally. A protected window is off limits altogether.
            Err(Reason::ProtectedInput) => facts.window.as_ref().is_some_and(|window| window.protected),
            _ => false,
        };
        if lost && matches!(request.op, Op::Act | Op::Replay | Op::Resume)
            && self.lease.as_ref().is_some_and(|lease| request.window.as_ref() == Some(&lease.window))
        {
            self.end(Reason::LeaseRevoked);
        }
        result
    }

    /// Everything that a request must satisfy, against the host's facts. It reads and changes nothing. What it answers
    /// is the risk of what is asked, if it can not be taken back and so needs the person's yes.
    fn gate(&self, request: &Request, facts: &Facts, now: Millis, resuming: bool) -> Result<Option<Risk>, Reason> {
        // The Thread is the host's to say. The request only claims one, and a claim that is not the host's is refused
        // before anything else of the request is looked at.
        match facts.thread.as_deref() {
            None => return Err(Reason::NoThread),
            Some(thread) if thread != request.thread => return Err(Reason::ThreadMismatch),
            Some(_) => {}
        }
        // A bot prepares, which is to look. It does nothing under a lease, even under the lease of its own Thread with
        // the right word: what it learns of a lease is the same whatever it says, which is nothing.
        if facts.caller != Caller::Agent && !request.op.is_view() {
            return Err(Reason::BotPreparesOnly);
        }
        match request.op {
            Op::Preview => {
                if let Some(seen) = window_of(request, facts)? {
                    off_limits(seen)?;
                }
                Ok(None)
            }
            Op::Show => {
                // A display has no element to point at, and is only looked at.
                let Some(seen) = window_of(request, facts)? else { return Ok(None) };
                off_limits(seen)?;
                fresh(request, seen)?;
                usable(one_target(facts)?)?;
                Ok(None)
            }
            // Everything else works under a lease, and a lease is a thing that only the host can give.
            Op::Stop | Op::Pause => self.lease_of(request).map(|_| None),
            Op::Act | Op::Replay | Op::Resume => {
                let lease = self.lease_of(request)?;
                if lease.controller_paused { return Err(Reason::Paused) }
                match (&lease.hold, request.op) {
                    (None, Op::Resume) if !resuming => return Err(Reason::NotPaused),
                    (Some(hold), Op::Resume) => hold.lets_go(now)?,
                    (Some(_), _) => return Err(Reason::Paused),
                    (None, _) => {}
                }
                if facts.selected.as_deref() != Some(request.thread.as_str()) {
                    return Err(Reason::ThreadNotSelected);
                }
                if request.scope == Scope::Display {
                    return Err(Reason::DisplayIsViewOnly);
                }
                if request.window.as_deref() != Some(lease.window.as_str()) {
                    return Err(Reason::WrongWindow);
                }
                let seen = window_of(request, facts)?.ok_or(Reason::WindowGone)?;
                off_limits(seen)?;
                if seen.identity != lease.identity {
                    return Err(Reason::AppChanged);
                }
                if !seen.foreground {
                    return Err(Reason::NotForeground);
                }
                fresh(request, seen)?;
                if request.op == Op::Resume {
                    return Ok(None);
                }
                if request.op == Op::Replay && self.was_acted(&request.thread, &lease.identity) {
                    return Err(Reason::ReplayNotNew);
                }
                let target = one_target(facts)?;
                usable(target)?;
                // Keys go to whatever has the keyboard, which a keyboard in protected input does not tell.
                if facts.protected_input && request.action.as_ref().is_some_and(Action::is_keyboard) {
                    return Err(Reason::ProtectedInput);
                }
                // A delete is held against a selection that an earlier request made in this window and nothing has undone.
                let selected = self.selected.iter().any(|note| note.window == lease.window && note.run == lease.identity);
                let from_action = request.action.as_ref().and_then(|action| action.risk().max(action.deletes_what_is_selected(selected)));
                let from_window = seen.prompt.then_some(Risk::Permission);
                let options = controls::for_window(&seen.id);
                if options.preview() {
                    if let Some(selector) = request.selector() { controls::show_cached(&seen.id, selector); }
                    return Err(Reason::PreviewOnly);
                }
                let step = (options.mode == controls::ExecutionMode::StepConfirm).then_some(Risk::Permission);
                let risk = [from_action, target.risk, from_window].into_iter().max().flatten();
                // Both admission and execution run this gate, including
                // requests carrying an approval from the host.
                if lease.block_risk && (risk.is_some() || request.action.as_ref().is_some_and(Action::is_keyboard)) {
                    return Err(Reason::ActionNotAllowed);
                }
                controls::guard_review(&seen.id, risk.is_some());
                Ok(risk.or(step))
            }
        }
    }

    fn was_acted(&self, thread: &str, identity: &str) -> bool {
        self.acted.iter().any(|(acted, run)| acted == thread && run == identity)
    }

    /// Notes what the step that was just cleared does to what is selected in the window of the lease. A selection that its
    /// keys make is noted at once, for a question that was not needed costs a press. A selection that they end is not taken
    /// off the note here, for the host has not done them yet and may never: the answer is what `delivered` takes away if it
    /// did. A step that leaves the window selected makes any such wait old. The note of another window stays as it is:
    /// nothing done here says what is selected there.
    fn remember_selection(&mut self, request: &Request) -> Option<Release> {
        let lease = self.lease.as_ref()?;
        let (window, run) = (lease.window.clone(), lease.identity.clone());
        let noted = self.selected.iter().position(|note| note.window == window && note.run == run);
        let after = request.action.as_ref().is_some_and(|action| action.leaves_something_selected(noted.is_some()));
        match (noted, after) {
            (None, false) => None,
            (None, true) => {
                if self.selected.len() == MOST_SELECTED {
                    self.selected.pop_front();
                }
                self.selected.push_back(Note { window, run, release: None });
                None
            }
            (Some(at), true) => {
                self.selected[at].release = None;
                None
            }
            (Some(at), false) => {
                self.releases += 1;
                self.selected[at].release = Some(self.releases);
                Some(Release { guard: Arc::clone(&self.token), id: self.releases, window, run })
            }
        }
    }

    /// Notes that the Thread did something in this run of an app, so that a replay is only of another one.
    fn remember_acted(&mut self, request: &Request, facts: &Facts) {
        let Some(seen) = facts.window.as_ref() else { return };
        if self.was_acted(&request.thread, &seen.identity) {
            return;
        }
        if self.acted.len() == MOST_ACTED {
            self.acted.pop_front();
        }
        self.acted.push_back((request.thread.clone(), seen.identity.clone()));
    }

    /// The lease that a request works under, or why there is none for it. A Thread that does not hold the lease is told
    /// that there is none, whoever holds it, and a word that is not the lease of its Thread is not looked up anywhere
    /// else.
    fn lease_of(&self, request: &Request) -> Result<&Lease, Reason> {
        let word = request.lease.as_deref().ok_or(Reason::Missing(Field::Lease))?;
        match self.lease.as_ref().filter(|lease| lease.thread == request.thread) {
            Some(lease) if same(&lease.id, word) => Ok(lease),
            Some(_) => Err(Reason::LeaseMismatch),
            None => Err(self
                .retired
                .iter()
                .find(|old| old.thread == request.thread && same(&old.lease, word))
                .map_or(Reason::NoLease, |old| old.why)),
        }
    }

    /// Ends the lease if its time is up. The lease lasts while `now` is before `expires_at`, and `now` never goes back.
    fn expire(&mut self, now: Millis) {
        if self.lease.as_ref().is_some_and(|lease| now >= lease.expires_at) {
            self.end(Reason::LeaseExpired);
        }
    }

    /// Ends the lease, for the reason, and remembers its word as one that is not to be used again.
    fn end(&mut self, why: Reason) {
        if let Some(lease) = self.lease.take() {
            if self.retired.len() == MOST_RETIRED {
                self.retired.pop_front();
            }
            self.retired.push_back(Retired { lease: lease.id, thread: lease.thread, why });
        }
        self.refused = None;
        self.flush();
    }

    /// Takes the time that the host tells. A host that tells an earlier time than before has a clock that cannot be
    /// believed, and nothing that depends on time is allowed on it.
    fn tick(&mut self, now: Millis) -> Result<(), Reason> {
        if now < self.last_now {
            return Err(Reason::ClockWentBack);
        }
        self.last_now = now;
        Ok(())
    }
}

/// The door of the boundary for a host that has not connected the guard: an object in, an object out. It reads the
/// request, and then refuses it, for nothing here can know a Thread, a lease or a window. A host that has a policy to ask
/// uses `Guard::decide` and `Verdict::to_json`.
pub fn handle(request: &Value) -> Value {
    Verdict::Deny(Request::parse(request).err().unwrap_or(Reason::Unwired)).to_json()
}

#[cfg(any(test, test_support))]
#[path = "attended_guard/rig.rs"]
mod rig;
#[cfg(test)]
#[path = "attended_guard/shape_tests.rs"]
mod shape_tests;

#[cfg(test)]
mod chord_tests;
#[cfg(test)]
#[path = "attended_guard/lease_tests.rs"]
mod lease_tests;
#[cfg(test)]
#[path = "attended_guard/stale_tests.rs"]
mod stale_tests;
#[cfg(test)]
#[path = "attended_guard/pause_tests.rs"]
mod pause_tests;
#[cfg(test)]
#[path = "attended_guard/approval_tests.rs"]
mod approval_tests;
#[cfg(test)]
#[path = "attended_guard/target_tests.rs"]
mod target_tests;
#[cfg(test)]
#[path = "attended_guard/bot_tests.rs"]
mod bot_tests;
#[cfg(test)]
#[path = "attended_guard/restart_tests.rs"]
mod restart_tests;
#[cfg(test)]
#[path = "attended_guard/races_tests.rs"]
mod races_tests;
#[cfg(test)]
#[path = "attended_guard/outcome_tests.rs"]
mod outcome_tests;
#[cfg(test)]
#[path = "attended_guard/model_tests.rs"]
mod model_tests;
#[cfg(test)]
#[path = "attended_guard/hostile_tests.rs"]
mod hostile_tests;
#[cfg(test)]
#[path = "attended_guard/select_tests.rs"]
mod select_tests;

#[cfg(test)]
mod controller_pause_tests {
    use super::{rig::*, *};

    #[test]
    fn blocked_risk_cannot_open_an_approval_or_spend_a_permit() {
        let mut guard = Guard::new();
        guard.grant_with_risk_block(grant(), NOW, true).unwrap();
        let permit = allowed(&mut guard, Op::Act, AT);
        let risky = finding(Some(Risk::Delete));
        assert!(matches!(guard.execute(permit, &risky, AT), Err(Reason::ActionNotAllowed)));
        for op in [Op::Act, Op::Replay] {
            assert!(matches!(guard.decide(&minimal(op), &risky, AT), Verdict::Deny(Reason::ActionNotAllowed)));
        }
        assert!(matches!(guard.decide(&sends(), &facts(), AT), Verdict::Deny(Reason::ActionNotAllowed)));
        assert!(guard.pending(AT).is_none());
    }

    #[test]
    fn resuming_the_same_lease_requires_a_new_risky_decision() {
        let request = sends();
        let (mut guard, now) = approved(&request, AT);
        guard.controller_pause(THREAD, LEASE, true);
        guard.controller_pause(THREAD, LEASE, false);
        assert!(matches!(guard.decide(&request, &facts(), now), Verdict::Deny(Reason::ApprovalNeeded)));
        assert!(guard.pending(now).is_some());
    }

    #[test]
    fn only_a_matching_resume_restores_control_and_the_original_expiry_stands() {
        let mut guard = held();
        let permit = allowed(&mut guard, Op::Act, AT);
        guard.controller_pause(THREAD, LEASE, true);
        guard.controller_pause(OTHER, LEASE, false);
        guard.controller_pause(THREAD, "other-lease", false);
        for op in [Op::Act, Op::Resume] {
            assert!(matches!(guard.decide(&minimal(op), &facts(), AT), Verdict::Deny(Reason::Paused)));
        }
        guard.controller_pause(THREAD, LEASE, false);
        assert!(guard.execute(permit, &facts(), AT).is_err());
        assert!(matches!(guard.decide(&minimal(Op::Act), &facts(), AT), Verdict::Allow(_)));
        assert!(matches!(guard.decide(&minimal(Op::Act), &facts(), NOW + TTL), Verdict::Deny(Reason::LeaseExpired)));
        for event in [HostEvent::Manual, HostEvent::Foreground, HostEvent::ThreadChanged] {
            let mut guard = held_still_by(event);
            guard.controller_pause(THREAD, LEASE, false);
            assert!(guard.holder(AT).is_none());
        }
    }
}
