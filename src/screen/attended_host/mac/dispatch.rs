//! One quiet interval per native action, including each member of a list.
//! The existing event tap remains armed throughout and owns double Escape.
use super::*;
use crate::screen::attended_host::policy::calm::{Break, Calm, SETTLE};
use crate::screen::tree::scene::{self, Scene};
use crate::screen::attended_ui as ui;
use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub(super) static MANUAL: AtomicBool = AtomicBool::new(false);

fn settle(id: u32) -> Result<Calm, Break> {
    let hands = baseline();
    let mut gate = Calm::new(Scene::observe(id).ok_or(Break::Changed)?, hands);
    let began = Instant::now();
    loop {
        let elapsed = began.elapsed();
        let now = Scene::observe(id);
        let state = attended_mac::state();
        if state == State::Paused(Why::Manual) { return Err(Break::Hands) }
        if gate.sample(elapsed, now.as_ref(), scene::hands(), state == State::Running)? {
            return Ok(gate);
        }
        std::thread::sleep((SETTLE - elapsed).min(Duration::from_millis(25)));
    }
}

fn hold() {
    if attended_mac::state() == State::Running {
        MANUAL.store(true, Ordering::SeqCst);
        attended_mac::handle(&json!({"v":1, "op":"pause"}));
    }
}

fn refused(reason: Break) -> Value {
    let (code, words) = match reason {
        Break::Hands => {
            hold();
            ("paused", "Mouse or keyboard input paused control. Resume before trying again.")
        }
        Break::Changed => ("occluded", "The window moved or is out of view. Check the window and look again."),
        Break::Held => ("paused", "Control was interrupted before the action."),
    };
    json!({"ok":false, "reason":words, "evidence":{"code":code, "state":attended_mac::state().word()}})
}

pub(super) fn call(request: &Value) -> Value {
    if !matches!(request["op"].as_str(), Some("act" | "replay")) {
        let reply = attended_mac::handle(request);
        if request["op"] == "resume" && reply["ok"] == true { MANUAL.store(false, Ordering::SeqCst) }
        return reply;
    }
    // Only the platform's own window token supplies the server number.
    // The adapter still verifies the full identity, grant, generation and frame.
    let Some(id) = request["window"].as_str().and_then(|s| s.strip_prefix("w1."))
        .and_then(|s| s.split('.').next()?.parse::<u32>().ok()) else { return refused(Break::Changed) };
    let thread = request["thread"].as_str().unwrap_or_default();
    let stamp = ui::with(|strip| strip.begin_calm(thread, id));
    let settled = settle(id);
    if let Some(stamp) = stamp { ui::with(|strip| strip.end_calm(stamp)) }
    let gate = match settled {
        Ok(gate) => gate,
        Err(reason) => return refused(reason),
    };
    if scene::hands() != gate.hands { return refused(Break::Hands) }
    let reply = scene::during(gate.hands, || attended_mac::handle(request));
    if scene::hands() != gate.hands {
        hold();
        // An action may already have reached the application. Keep its
        // receipt so it cannot be retried as an unsent step.
        if reply["ok"] != true && reply["evidence"]["code"] != "unconfirmed" {
            return refused(Break::Hands);
        }
    }
    reply
}

// A list can spend time looking again between presses. Carry the first
// physical sample across those gaps, even for a move below the tap's
// normal drift threshold. No input is sampled for stand-in platforms.
thread_local! {
    static BATCH: std::cell::Cell<Option<Option<[u32; 10]>>> = const { std::cell::Cell::new(None) };
}

pub(crate) fn batch<R>(run: impl FnOnce() -> R) -> R {
    struct Reset(Option<Option<[u32; 10]>>);
    impl Drop for Reset {
        fn drop(&mut self) { BATCH.set(self.0) }
    }
    let _reset = Reset(BATCH.replace(Some(None)));
    run()
}

fn baseline() -> [u32; 10] {
    match BATCH.get() {
        Some(Some(before)) => before,
        Some(None) => {
            let before = scene::hands();
            BATCH.set(Some(Some(before)));
            before
        }
        None => scene::hands(),
    }
}
