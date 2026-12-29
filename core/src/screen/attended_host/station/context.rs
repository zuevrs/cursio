//! A short-lived preview of the selected window, scoped to one grant. The
//! composer never waits for a native read and never receives field values.
use super::*;
use crate::screen::attended_agent::context::{controls, label, prompt};
use std::time::{Duration, Instant};

pub(super) struct Snapshot {
    at: Instant,
    frame: String,
    title: Option<String>,
    hints: Vec<Value>,
    first: Option<Value>,
}

fn body(reply: &Value) -> Option<Value> {
    serde_json::from_str(reply["content"][0]["text"].as_str()?).ok()
}

pub fn active_share_prompt_context(owner: &str) -> Option<String> {
    station_for_the_wait()?.context_for(owner)
}

/// Called on the bridge worker after arm, including a change of access.
pub(in crate::screen::attended_host) fn prime_window(live: &Arc<Live>, owner: &str) {
    let Some(station) = station_for_the_wait() else { return };
    let Some(lease) = live.controller().lease_of(owner) else { return };
    prime(&station, live, owner, &lease);
}

/// Refresh a still-unused preview during dictation. Never supersede a frame
/// that an agent is already using or a review that is waiting for a click.
pub fn prepare_share_turn(owner: &str) {
    let Some(station) = station_for_the_wait() else { return };
    let Some((lease, ..)) = station.session_options(owner) else { return };
    let owner = owner.to_owned();
    let run = station.run.clone();
    run(Box::new(move || {
        let live = station.task.locked().as_ref().filter(|t| t.thread == owner).map(|t| t.live.clone());
        if let Some(live) = live { prime(&station, &live, &owner, &lease); }
    }));
}

fn prime(station: &Station, live: &Live, owner: &str, lease: &str) {
    let Some(gate) = station.with_session(owner, lease, |s| s.preview_gate.clone()) else { return };
    let Ok(guard) = gate.try_lock() else { return };
    let Some(facts) = live.controller().lease_facts(owner).filter(|f| f.id == lease && !f.paused && f.scope == attended::Scope::Window) else { return };
    if station.with_session(owner, lease, |s| {
        s.dispatching.is_none() && s.waiting.is_none() && s.visual.review(now_ms()).is_none()
            && (facts.frame.is_none() || s.snapshot.as_ref().is_some_and(|p| p.first.is_some()
                && facts.frame.as_ref() == Some(&p.frame) && p.at.elapsed() > Duration::from_secs(1)))
    }) != Some(true) || live.controller().state(owner).asking.is_some() { return }
    let reply = live.call(owner, &json!({"op":"preview"}));
    let Some(frame) = station.remember_preview(live, owner, lease, reply, true) else { return };
    // A sparse AX tree may need OCR. Use the same scoped picture path and
    // privacy checks as MCP. No picture was delivered to the agent.
    drop(guard);
    if !crate::screen::ocr::available() || !current(live, owner, lease, &frame) { return }
    let picture = super::super::relay::local_picture(live, owner, &frame);
    if current(live, owner, lease, &frame) { station.remember_ocr(owner, lease, &frame, &picture); }
}

fn current(live: &Live, owner: &str, lease: &str, frame: &str) -> bool {
    live.controller().lease_facts(owner).is_some_and(|f| f.id == lease && !f.paused && f.frame.as_deref() == Some(frame))
}

impl Station {
    fn context_for(&self, owner: &str) -> Option<String> {
        let known = {
            let seen = self.seen.try_lock().ok()?;
            if seen.selected.as_deref() != Some(owner) { return None }
            seen.threads.get(owner)?.clone()
        };
        let (live, sessions, blocks) = {
            let task = self.task.try_lock().ok()?;
            let task = task.as_ref().filter(|t| t.thread == owner && Arc::ptr_eq(&known, &t.facts))?;
            (task.live.clone(), task.sessions.clone(), task.blocks.clone())
        };
        let facts = live.controller().lease_facts(owner)?;
        if facts.scope != attended::Scope::Window || facts.paused { return None }
        let mut target = None;
        self.face.with(&mut |ui| {
            if ui.is_of(owner) && let Some(live) = ui.live().filter(|l| l.paused.is_none()) {
                target = Some(live.scope.clone());
            }
        });
        let ui::Scope::Window { id, app, title } = target? else { return None };
        let held = sessions.try_lock().ok()?;
        let s = held.as_ref().filter(|s| s.window == id && s.lease == facts.id && blocks.load(Ordering::SeqCst) == 0)?;
        let recent = s.snapshot.as_ref().filter(|p| p.at.elapsed() <= Duration::from_secs(5)
            && facts.frame.as_ref() == Some(&p.frame) && s.dispatching.is_none());
        let title = recent.and_then(|p| p.title.as_deref()).unwrap_or(&title);
        Some(prompt(&app, title, s.can_act, s.visual.is_opted_in(), recent.map_or(&[], |p| p.hints.as_slice())))
    }

    /// The very first plain preview can reuse the scoped tree already
    /// registered with the agent adapter. Never replay it for verification.
    pub(super) fn preview_window(&self, live: &Live, owner: &str, args: &Value) -> Value {
        let Some(lease) = live.controller().lease_of(owner) else { return live.call(owner, args) };
        let Some(gate) = self.with_session(owner, &lease, |s| s.preview_gate.clone()) else { return live.call(owner, args) };
        let _guard = gate.locked();
        let Some(facts) = live.controller().lease_facts(owner).filter(|f| f.id == lease) else { return closed() };
        if let Some(Some(reply)) = self.with_session(owner, &lease, |s| {
            let warm = s.snapshot.as_mut()?;
            let first = warm.first.take()?;
            (warm.at.elapsed() <= Duration::from_secs(1) && facts.frame.as_ref() == Some(&warm.frame)).then_some(first)
        }) { return reply }
        let reply = live.call(owner, args);
        self.remember_preview(live, owner, &lease, reply.clone(), false);
        reply
    }

    fn remember_preview(&self, live: &Live, owner: &str, lease: &str, reply: Value, warm: bool) -> Option<String> {
        if reply["isError"] != false { return None }
        let data = body(&reply)?;
        let frame = data["tree"]["frame"].as_str()?;
        let (hints, fallback) = controls(&data["tree"]["root"]);
        let title = data["evidence"]["window"]["title"].as_str().map(label);
        let id = self.with_session(owner, lease, |s| s.window)?;
        let place = self.platform.window_place(id).map(|p| ui::Rect::new(p.x, p.y, p.w, p.h));
        if !current(live, owner, lease, frame) { return None }
        self.with_session(owner, lease, |s| {
            if s.dispatching.is_some() || !s.visual.is_window() { return None }
            s.place = place;
            s.snapshot = Some(Snapshot { at: Instant::now(), frame: frame.to_owned(), title, hints, first: warm.then_some(reply) });
            fallback.then(|| frame.to_owned())
        })?
    }

    fn remember_ocr(&self, owner: &str, lease: &str, frame: &str, reply: &Value) {
        let Some(data) = body(reply).filter(|v| v["ok"] == true) else { return };
        self.with_session(owner, lease, |s| {
            let Some(snapshot) = s.snapshot.as_mut().filter(|p| p.frame == frame) else { return };
            for hit in data["evidence"]["grounding"].as_array().into_iter().flatten() {
                if snapshot.hints.len() >= 8 { break }
                if hit["source"] != "ocr" { continue }
                let text = label(hit["text"].as_str().unwrap_or_default());
                if !text.is_empty() { snapshot.hints.push(json!({"ocr":text})); }
            }
        });
    }

    pub(super) fn access_reply(&self, live: &Live, bridge: &Bridge, owner: &str, lease: &str, reply: &Value) {
        let Some(data) = body(reply) else { return };
        let step = &data["evidence"]["proposed"];
        if data["evidence"]["code"] == "view_only" && let Some(action) = step["action"].as_str()
            && let Some(name) = step["label"].as_str()
            && self.with_session(owner, lease, |s| !s.can_act && s.visual.is_window()) == Some(true)
            && live.controller().lease_of(owner).as_deref() == Some(lease)
        {
            bridge.describe_work(owner, action, name);
        }
    }
}
