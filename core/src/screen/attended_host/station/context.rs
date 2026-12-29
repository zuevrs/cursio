//! A short-lived preview of the selected window, scoped to one grant. The
//! composer never waits for a native read and never receives field values.
use super::*;
use crate::screen::attended_agent::context::{controls, label, observation_id, prompt};
use std::time::{Duration, Instant};

pub(super) struct Snapshot {
    at: Instant,
    owner: String,
    lease: String,
    window: String,
    generation: String,
    frame: String,
    observation_id: String,
    title: Option<String>,
    hints: Vec<Value>,
    first: Option<Value>,
}

impl Snapshot {
    fn matches(&self, facts: &attended::LeaseFacts) -> bool {
        !facts.paused && self.owner == facts.thread && self.lease == facts.id && self.window == facts.window
            && self.generation == facts.generation && facts.frame.as_ref() == Some(&self.frame)
    }
}

fn refreshing(reason: &str) -> String {
    format!("DeskDive shared window unavailable ({reason}). Do not act or use another tool. \
        Request a fresh screen_attended preview when sharing is ready. If unavailable, ask the person to retry.")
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
    let owner = owner.to_owned();
    let run = station.run.clone();
    run(Box::new(move || {
        let live = station.task.locked().as_ref().filter(|t| t.thread == owner).map(|t| t.live.clone());
        if let Some(live) = live && let Some(lease) = live.controller().lease_of(&owner) {
            prime(&station, &live, &owner, &lease);
        }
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
        // Establish intent independently of the worker locks. None means this
        // Thread has no window share. Busy and paused never reveal old labels.
        let mut target = None;
        self.face.with(&mut |ui| {
            if !ui.is_of(owner) { return }
            target = match ui.step() {
                ui::Step::Live(live) => Some((live.scope.clone(), live.paused.is_some())),
                ui::Step::Starting(p) | ui::Step::Preview(p) => Some((p.scope.clone(), true)),
                _ => None,
            };
        });
        let (ui::Scope::Window { id, app, title }, waiting) = target? else { return None };
        if waiting { return Some(refreshing("paused or awaiting permission")) }
        let read = || -> Result<String, &'static str> {
            let known = {
                let seen = self.seen.try_lock().map_err(|_| "refreshing recipient")?;
                if seen.selected.as_deref() != Some(owner) { return Err("recipient changed") }
                seen.threads.get(owner).ok_or("recipient unavailable")?.clone()
            };
            let (live, sessions, blocks) = {
                let task = self.task.try_lock().map_err(|_| "refreshing share")?;
                let task = task.as_ref().filter(|t| t.thread == owner && Arc::ptr_eq(&known, &t.facts))
                    .ok_or("recipient unavailable")?;
                (task.live.clone(), task.sessions.clone(), task.blocks.clone())
            };
            let facts = live.controller().lease_facts(owner).filter(|f| f.scope == attended::Scope::Window && !f.paused)
                .ok_or("waiting for permission")?;
            let held = sessions.try_lock().map_err(|_| "refreshing observation")?;
            let s = held.as_ref().filter(|s| s.window == id && s.lease == facts.id && blocks.load(Ordering::SeqCst) == 0
                && s.dispatching.is_none()).ok_or("refreshing window")?;
            let recent = s.snapshot.as_ref().filter(|p| p.at.elapsed() <= Duration::from_secs(5) && p.matches(&facts));
            let title = recent.and_then(|p| p.title.as_deref()).unwrap_or(&title);
            let mut context = prompt(&app, title, s.can_act, s.visual.is_opted_in(), recent.map_or(&[], |p| p.hints.as_slice()));
            match recent {
                Some(p) => context.push_str(&format!(" Observation ID {}.", p.observation_id)),
                None => context.push_str(" Window controls are refreshing. Wait for a new preview before acting."),
            }
            if !self.listed.try_lock().is_ok_and(|listed| listed.get(owner) == Some(&facts.id)) {
                context.push_str(" Waiting for screen_attended. If it is unavailable, ask to retry. Do not use another tool.");
            }
            Ok(context)
        };
        Some(read().unwrap_or_else(refreshing))
    }

    /// The very first plain preview can reuse the scoped tree already
    /// registered with the agent adapter. Never replay it for verification.
    pub(super) fn preview_window(&self, live: &Live, owner: &str, args: &Value) -> Value {
        let Some(lease) = live.controller().lease_of(owner) else { return live.call(owner, args) };
        let Some(gate) = self.with_session(owner, &lease, |s| s.preview_gate.clone()) else { return live.call(owner, args) };
        let _guard = gate.locked();
        let Some(facts) = live.controller().lease_facts(owner).filter(|f| f.id == lease) else { return closed() };
        if facts.scope != attended::Scope::Window { return live.call(owner, args) }
        let Some((first, warm)) = self.with_session(owner, &lease, |s| {
            let first = s.snapshot.as_ref().is_none_or(|p| p.first.is_some());
            let warm = s.snapshot.as_mut().and_then(|p| {
                let reply = p.first.take()?;
                (p.at.elapsed() <= Duration::from_secs(1) && p.matches(&facts)).then_some(reply)
            });
            (first, warm)
        }) else { return closed() };
        let reply = warm.unwrap_or_else(|| {
            let reply = live.call(owner, args);
            self.remember_preview(live, owner, &lease, reply.clone(), false);
            reply
        });
        let Some(tree) = body(&reply).filter(|v| v["ok"] == true) else { return reply };
        let Some(frame) = tree["tree"]["frame"].as_str() else { return closed() };
        let valid = || current(live, owner, &lease, frame)
            && self.with_session(owner, &lease, |s| s.dispatching.is_none()) == Some(true);
        if !valid() { return closed() }
        // Only a listed client gets an automatic picture. Use its own checked
        // image request, so masks, capability checks and receipts still apply.
        if first && self.offered_under(owner, &lease) {
            let mut picture = live.call(owner, &json!({"op":"preview","frame":frame,"image":{"max_bytes":1048576}}));
            if !valid() { return closed() }
            if let Some(mut data) = body(&picture).filter(|v| v["ok"] == true && v["tree"]["frame"] == frame
                && v["observation_id"].is_string() && picture["content"][1]["type"] == "image")
            {
                self.remember_ocr(owner, &lease, frame, &picture);
                data["tree"] = tree["tree"].clone();
                picture["content"][0]["text"] = data.to_string().into();
                return if valid() { picture } else { closed() };
            }
        }
        reply
    }

    fn remember_preview(&self, live: &Live, owner: &str, lease: &str, reply: Value, warm: bool) -> Option<String> {
        if reply["isError"] != false { return None }
        let data = body(&reply)?;
        let frame = data["tree"]["frame"].as_str()?;
        let window = data["tree"]["window"].as_str()?.to_owned();
        let generation = data["tree"]["generation"].as_str()?.to_owned();
        let observation_id = observation_id(owner, lease, &window, &generation, frame);
        let (hints, fallback) = controls(&data["tree"]["root"]);
        let title = data["evidence"]["window"]["title"].as_str().map(label);
        let id = self.with_session(owner, lease, |s| s.window)?;
        let place = self.platform.window_place(id).map(|p| ui::Rect::new(p.x, p.y, p.w, p.h));
        if !live.controller().lease_facts(owner).is_some_and(|f| f.id == lease && f.thread == owner && !f.paused
            && f.window == window && f.generation == generation && f.frame.as_deref() == Some(frame)) { return None }
        self.with_session(owner, lease, |s| {
            if s.dispatching.is_some() || !s.visual.is_window() { return None }
            s.place = place;
            s.snapshot = Some(Snapshot { at: Instant::now(), owner: owner.to_owned(), lease: lease.to_owned(),
                window, generation, frame: frame.to_owned(), observation_id, title, hints, first: warm.then_some(reply) });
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
                if !text.is_empty() && !snapshot.hints.iter().any(|v| v["ocr"] == text) {
                    snapshot.hints.push(json!({"source":"ocr","ocr":text,"confidence":hit["confidence"]}));
                }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screen::attended_host::{station::tests::scene, tests::THREAD};

    #[test]
    fn first_listed_client_gets_the_scoped_tree_even_without_image_support() {
        let app = super::super::isolated::Isolated::new(11);
        app.up(THREAD);
        app.go(THREAD);
        assert!(active_share_prompt_context(THREAD).unwrap().contains("Waiting for screen_attended"));
        assert!(app.lists_the_tool());
        let (read, failed) = app.looks();
        assert!(!failed, "{read}");
        assert!(read["tree"]["frame"].is_string() && read["tree"]["root"].is_object());
        assert!(!read.to_string().contains("hunter2"));
        app.stop();
        assert!(app.looks().1);
    }

    #[test]
    fn busy_share_preserves_intent_but_withholds_cached_window_data() {
        let scene = scene();
        scene.thread(THREAD);
        scene.station.select(Some(THREAD));
        scene.go(THREAD);
        let station = &scene.station;
        let busy = || {
            let context = station.context_for(THREAD).unwrap();
            assert!(context.contains("screen_attended") && context.contains("refreshing"));
            assert!(!context.contains("Notes") && !context.contains("Save"));
            assert!(station.context_for("another").is_none());
        };
        { let _seen = station.seen.locked(); busy(); }
        { let _task = station.task.locked(); busy(); }
        let sessions = station.task.locked().as_ref().unwrap().sessions.clone();
        { let _session = sessions.locked(); busy(); }
        assert!(station.context_for(THREAD).unwrap().contains("Notes"));
        scene.press(ui::Intent::Stop);
        assert!(station.context_for(THREAD).is_none());
    }
}
