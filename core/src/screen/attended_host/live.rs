//! Strip actions for the current lease. Native dispatch runs on a worker without holding
//! the session lock, so that a stop, replacement or change of Thread can still interrupt it.
use super::*;
use crate::screen::attended_visual::{
    ReviewSnapshot, frame_gate::FrameGate, delivery::{SurfaceDriver, VisualExecutor}, plan::{LiveSurface, SurfaceError, SurfaceRect},
};
use SurfaceError::*;
#[path = "readback.rs"]
mod readback;

#[cfg(all(windows, feature = "windows-automation"))]
use crate::screen::attended_win::platform;

pub(super) fn display(_window: u32, _bounds: SurfaceRect) -> Option<(u32, f64)> {
    #[cfg(target_os = "macos")]
    { crate::screen::attended_visual::mac_driver::display(_bounds) }
    #[cfg(all(windows, feature = "windows-automation"))]
    { platform::visual_target(_window).map(|(_, _, _, id, scale, _)| (id, scale)) }
    #[cfg(not(any(target_os = "macos", all(windows, feature = "windows-automation"))))]
    { None }
}

#[cfg(all(target_os = "macos", not(any(test, test_support))))]
pub(super) fn protection(id: u32) -> (bool, bool) {
    use crate::screen::{self, AxNode};
    #[link(name = "Carbon", kind = "framework")]
    unsafe extern "C" { fn IsSecureEventInputEnabled() -> u8; }
    fn protected(nodes: &[AxNode]) -> bool {
        nodes.iter().any(|n| n.is_secure() || n.omitted_children != 0 || protected(&n.children))
    }
    let password = screen::windows_on_screen().ok().and_then(|windows| {
        let window = windows.iter().find(|w| w.id == id && w.is_app_window() && !w.is_cursios())?;
        screen::mac::tree(window, screen::MOST_TREE_DEPTH).ok()
    }).is_none_or(|nodes| protected(&nodes));
    // SAFETY: Carbon returns a Boolean byte and accepts no arguments.
    (password, unsafe { IsSecureEventInputEnabled() != 0 })
}

#[cfg(all(windows, feature = "windows-automation", not(any(test, test_support))))]
pub(super) fn protection(id: u32) -> (bool, bool) {
    platform::visual_target(id).map_or((true, true), |(_, _, _, _, _, password)| (password, secure_desktop()))
}

#[cfg(all(windows, feature = "windows-automation"))]
fn secure_desktop() -> bool {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn OpenInputDesktop(flags: u32, inherit: i32, access: u32) -> isize;
        fn GetUserObjectInformationW(handle: isize, index: i32, data: *mut std::ffi::c_void, bytes: u32, needed: *mut u32) -> i32;
        fn CloseDesktop(handle: isize) -> i32;
    }
    let mut name = [0u16; 32];
    let mut used = 0;
    // SAFETY: Read the desktop name into a bounded UTF-16 buffer, then release the borrowed desktop access.
    unsafe {
        let desktop = OpenInputDesktop(0, 0, 1);
        if desktop == 0 { return true; }
        let read = GetUserObjectInformationW(desktop, 2, name.as_mut_ptr().cast(), std::mem::size_of_val(&name) as u32, &mut used);
        CloseDesktop(desktop);
        read == 0 || used != 16 || name[7] != 0 || !String::from_utf16_lossy(&name[..7]).eq_ignore_ascii_case("Default")
    }
}

#[cfg(any(any(test, test_support), not(any(target_os = "macos", all(windows, feature = "windows-automation")))))]
pub(super) fn protection(_: u32) -> (bool, bool) { (true, true) }

/// A small modal can occlude the next point without changing many pixels.
/// Only inspect roles in the native outline. Never export its text or handles.
fn batch_frame(tree: &Value) -> Result<String, SurfaceError> {
    fn modal(node: &Value) -> bool {
        matches!(node["role"].as_str(), Some("AXSheet" | "AXDialog" | "AXPopover" | "AXMenu" | "Dialog" | "Menu"))
            || node["children"].as_array().is_some_and(|children| children.iter().any(modal))
    }
    let outline = tree["tree"].as_str().and_then(|s| attended::parse_outline(s, ""));
    if modal(outline.as_ref().unwrap_or(&tree["tree"])) { return Err(ViewChanged); }
    tree["evidence"]["frame"].as_str().map(str::to_owned).ok_or(FrameStale)
}

/// The first read verifies the delivered image. Each later step checks
/// its own target against that image and the window against the last read.
struct Samples {
    actions: Vec<VisualAction>,
    before: Option<readback::State>,
    previous: Vec<u8>,
    frame: String,
    effects: Vec<Value>,
}

impl Samples {
    fn record(&mut self, mut effect: Value) {
        // Both text drivers return only after focus, selection and the
        // resulting value have been verified on the original field.
        if matches!(self.actions.get(self.effects.len()), Some(VisualAction::TypeText { .. })) {
            effect["text_verified"] = true.into();
        }
        let sent = !matches!(self.actions.get(self.effects.len()), Some(VisualAction::Wait { .. }));
        if !sent { effect["dispatch"] = "none".into(); }
        effect["dispatched"] = sent.into();
        effect["completed_steps"] = (self.effects.len() + 1).into();
        effect["effect"] = effect["status"].clone();
        self.effects.push(effect);
    }

    fn dispatched(&self, completed: usize) -> bool {
        self.actions.iter().take(completed).any(|a| !matches!(a, VisualAction::Wait { .. }))
    }

    fn receipt(&self, text: &mut Value, completed: usize) {
        let steps = &self.effects[..completed.min(self.effects.len())];
        let sent = self.dispatched(completed);
        text["completed_steps"] = completed.into();
        text["dispatched"] = sent.into();
        text["dispatch"] = if sent { "sent" } else { "none" }.into();
        text["steps"] = json!(steps);
        text["next_observation"] = json!({"observation_id":text["observation_id"],"frame":text["tree"]["frame"]});
        text["effect"] = steps.last().map_or_else(|| json!("unverified"), |step| step["status"].clone());
        text["retryable"] = false.into();
        if text["effect"] == "unverified" {
            text["next"] = "inspect_observation_do_not_repeat".into();
        }
    }

    fn sample(&mut self, platform: &dyn Platform, grant: &attended::LeaseFacts, anchor: &SurfaceAnchor,
        original: &[u8], approved: &crate::screen::attended_visual::frame_gate::LumaFrame, advance: bool)
        -> Result<String, SurfaceError>
    {
        if grant.generation != anchor.generation { return Err(GenerationMismatch) }
        let (w, h) = crate::term_images::image_dimensions(original).ok_or(InvalidFrame)?;
        if advance || self.before.is_none() {
            let tree = readback::tree(platform, grant)?;
            self.frame = batch_frame(&tree)?;
            #[cfg(target_os = "macos")]
            if !advance && Some(&self.frame) != grant.frame.as_ref() { return Err(FrameStale) }
            let state = readback::State::read(&tree["tree"]);
            let png = readback::picture(platform, grant, &self.frame, w.max(h))?;
            if let Some(before) = self.before.replace(state) {
                let changed = crate::screen::attended_visual::pixels(&png).ok_or(InvalidFrame)?
                    != crate::screen::attended_visual::pixels(&self.previous).ok_or(InvalidFrame)?;
                self.record(before.change(self.before.as_ref().ok_or(FrameStale)?, changed));
            }
            let step = self.actions.get(self.effects.len()).ok_or(InvalidBatch)?;
            if advance { FrameGate::check_view(approved, anchor, &png)?; }
            let editing = self.before.as_ref().is_some_and(readback::State::editing);
            if matches!(step, VisualAction::TypeText { .. }) && !editing { return Err(InvalidKeyboard) }
            FrameGate::check_step(original, &png, step, anchor, advance, editing)?;
            self.previous = png;
        } else {
            // The pointer has moved. Recheck the target just before down.
            let step = self.actions.get(self.effects.len()).ok_or(InvalidBatch)?;
            let png = readback::picture(platform, grant, &self.frame, w.max(h))?;
            FrameGate::check_step(&self.previous, &png, step, anchor, false,
                self.before.as_ref().is_some_and(readback::State::editing))?;
        }
        Ok(if self.effects.is_empty() { anchor.frame_sha256.clone() } else { crate::sha256::hex(&self.previous) })
    }
}

impl Station {
    /// An image grant alone does not permit proposing physical input.
    pub(in crate::screen) fn visual_access(owner: &str, lease: &str, frame: Option<&str>)
        -> Option<(bool, Option<String>)>
    {
        station_for_the_wait()?.with_session(owner, lease, |s| {
            if !s.can_act || !s.visual.is_window() || host::options(lease).is_some_and(|o| o.0.preview()) {
                return None;
            }
            let granted = s.visual.is_opted_in();
            let delivered = s.visual.anchor().filter(|_| granted && frame.is_some() && s.frame.as_deref() == frame)
                .map(|anchor| anchor.frame_sha256.clone());
            Some((granted, delivered))
        })?
    }

    /// Read only the PNG already cleared for delivery. Never recapture the
    /// window or write recognized words to the trace.
    pub(in crate::screen) fn ocr_hits(encoded: &str) -> Option<Value> {
        use crate::screen::{attended_agent::scoped, ocr};
        let png = crate::term_images::decode_base64(encoded.as_bytes())?;
        let hits = match ocr::recognize_png(&png, 400) {
            Ok(hits) => hits,
            Err(error) => return Some(json!({"status":ocr::failure(&error)})),
        };
        // A duplicate just beyond the response limit still makes a point unsafe.
        let mut lines = hits.into_iter().filter(|h| !scoped::looks_secret(&h.text) && !scoped::says_secret(&h.text));
        let first: Vec<_> = lines.by_ref().take(32).collect();
        let key = |h: &ocr::TextHit| crate::screen::attended_agent::context::label_key(crate::graphemes::head(&h.text, 200));
        let overflow: std::collections::HashSet<_> = lines.map(|h| key(&h)).collect();
        let lines: Vec<_> = first.into_iter().filter(|h| !overflow.contains(&key(h)))
            .map(|h| json!({
                "text": crate::graphemes::head(&h.text, 200),
                "x": h.x, "y": h.y, "width": h.width, "height": h.height, "confidence": h.confidence,
            })).collect();
        Some(Value::Array(lines))
    }

    /// Expose the transform without disclosing desktop coordinates.
    pub(in crate::screen) fn preview_surface(&self, owner: &str, lease: &str) -> Option<Value> {
        let id = self.with_session(owner, lease, |s| s.visual.is_window().then_some(s.window))??;
        let p = self.platform.window_place(id)?;
        let bounds = SurfaceRect { x: p.x, y: p.y, width: p.w, height: p.h };
        let (screen, scale) = display(id, bounds)?;
        let identity = json!([lease, id, screen, scale, p.x, p.y, p.w, p.h]);
        Some(json!({"transform_id":crate::sha256::hex(identity.to_string().as_bytes()),"scale":scale,
            "extent":[p.w,p.h],"origin":"window_top_left"}))
    }

    fn current_visual(&self) -> Option<(String, String, Arc<Live>)> {
        let task = self.task.try_lock().ok()?;
        let task = task.as_ref().filter(|t| t.blocks.load(Ordering::SeqCst) == 0)?;
        let sessions = task.sessions.try_lock().ok()?;
        let session = sessions.as_ref().filter(|s| s.visual.is_window())?;
        Some((task.thread.clone(), session.lease.clone(), task.live.clone()))
    }

    pub(super) fn trace_flags(&self, owner: &str, lease: &str) -> (bool, bool) {
        self.with_session(owner, lease, |s| (s.trace.state() != TraceState::Off).then_some(s.window))
            .flatten().map_or((true, true), protection)
    }

    pub fn visual_control_enabled(&self) -> bool {
        self.current_visual().and_then(|(owner, lease, _)| self.with_session(&owner, &lease, |s| s.visual.is_opted_in()))
            .unwrap_or(false)
    }

    pub fn set_visual_control(&self, enabled: bool) {
        let Some((owner, lease, _)) = self.current_visual() else { return };
        self.with_session(&owner, &lease, |s| {
            if !enabled { s.invalidate(); }
            s.visual.set_opt_in(enabled);
        });
        self.refresh_overlay();
    }

    pub fn pending_visual_review(&self) -> Option<ReviewSnapshot> {
        let (owner, lease, _) = self.current_visual()?;
        self.with_session(&owner, &lease, |s| {
            let now = now_ms();
            let review = s.visual.review(now).filter(|r| r.pending(now))?;
            Some(ReviewSnapshot { summary: review.summary().to_owned(), action: review.action(),
                deadline_ms: review.deadline_ms(), token: review.token() })
        })?
    }

    pub fn reject_visual_review(&self) {
        if let Some(review) = self.pending_visual_review() { self.reject_visual_token(review.token); }
    }

    pub fn reject_visual_token(&self, token: Token) {
        let Some((owner, lease, _)) = self.current_visual() else { return };
        let flags = self.trace_flags(&owner, &lease);
        self.with_session(&owner, &lease, |s| {
            if s.visual.reject_pending(token).is_ok() { s.waiting = None; s.record(TraceEventKind::VisualApprove, "denied", flags); }
        });
        self.refresh_overlay();
    }

    pub fn approve_visual_review(&self) -> Result<String, String> {
        let review = self.pending_visual_review().ok_or("No pending visual action")?;
        self.approve_visual_token(review.token)
    }

    pub fn approve_visual_token(&self, token: Token) -> Result<String, String> {
        let (owner, lease, _) = self.current_visual().ok_or("Window unavailable")?;
        self.with_session(&owner, &lease, |s| {
            s.visual.review(now_ms()).filter(|r| r.token() == token).ok_or("Review closed")?;
            let (_, send) = s.waiting.as_ref().filter(|(waiting, _)| *waiting == token).ok_or("Review closed")?;
            send.send(()).map_err(|_| "Review closed")
        }).ok_or("Window unavailable")??;
        Ok("Approved".into())
    }

    pub(super) fn execute_visual(&self, token: Token, automatic: bool) -> Value {
        let Some((owner, lease, live)) = self.current_visual() else { return stopped(0, "window_unavailable") };
        let options = host::options(&lease).map(|v| v.0).unwrap_or_default();
        let flags = self.trace_flags(&owner, &lease);
        let attempt = self.with_session(&owner, &lease, |s| {
            if !s.can_act || s.dispatching.is_some() || s.frame.is_none() { return Err(ApprovalRequired); }
            let review = s.visual.review(now_ms()).ok_or(ReviewClosed)?;
            if options.preview() || automatic && !host::automatic(&lease, !routine_visual(&review.action())) {
                return Err(ApprovalRequired);
            }
            s.visual.approve_pending(token, now_ms())?;
            s.waiting = None;
            let attempt = s.visual.take_attempt()?;
            s.dispatching = Some(token);
            s.record(TraceEventKind::VisualApprove, "allowed", flags);
            Ok(attempt)
        });
        let Some(Ok(mut attempt)) = attempt else { return stopped(0, "approval_unavailable") };
        self.refresh_overlay();
        let mut delivery = attempt.review(now_ms()).map(|r| r.action()).zip(attempt.state_hash().map(str::to_owned));
        let anchor = attempt.anchor().cloned();
        let actions = match delivery.as_ref().map(|(action, _)| action) {
            Some(VisualAction::Batch(batch)) => batch.actions.clone(),
            Some(action) => vec![action.clone()],
            None => Vec::new(),
        };
        let samples = std::cell::RefCell::new(Samples { actions, before: None, previous: Vec::new(),
            frame: String::new(), effects: Vec::new() });
        let capturing = std::cell::Cell::new(false);
        let mut completed = 0;
        let mut successor = None;
        let current = || {
            let now = host::options(&lease).map(|v| v.0).unwrap_or_default();
            if now != options || now.preview() || automatic && !host::automatic(&lease, false) { return None }
            let facts = live.controller().lease_facts(&owner)?;
            if facts.id != lease || facts.paused || facts.authority != attended::Authority::Do
                || facts.scope != attended::Scope::Window || facts.frame.is_none() { return None; }
            self.with_session(&owner, &lease, |s| {
                (s.dispatching == Some(token) && (capturing.get() || s.frame == facts.frame) && s.visual.is_opted_in()).then_some(facts)
            })?
        };
        let result = (|| {
            let anchor = anchor.as_ref().ok_or(FrameStale)?;
            current().ok_or(OptInRequired)?;
            if self.platform.lent_app_in_front() == Some(false) {
                live.hand_over(&owner).map_err(|_| NotForeground)?;
            }
            std::thread::sleep(options.delay());
            let mut capture = || {
                current().ok_or(TakeoverDetected)?;
                // Input stopped. Clear the old comparison slot before
                // capture so the returned observation remains reusable.
                let hover = self.with_session(&owner, &lease, |s| {
                    if s.dispatching != Some(token) || !s.visual.is_opted_in() { return Err(TakeoverAfterDispatch) }
                    let (action, digest) = delivery.take().ok_or(FrameStale)?;
                    let hover = match &action {
                        VisualAction::Batch(batch) => matches!(batch.actions.last(), Some(VisualAction::Hover { .. })),
                        _ => matches!(action, VisualAction::Hover { .. }),
                    };
                    s.visual.delivered(action, &digest);
                    Ok(hover)
                }).ok_or(TakeoverAfterDispatch)??;
                capturing.set(true);
                let (surface, reply) = self.successor(&live, anchor, &current, hover, &mut samples.borrow_mut())?;
                successor = Some(reply);
                Ok(surface)
            };
            self.dispatch_visual(&mut attempt, anchor, &current, &mut capture, &mut completed, &samples)
        })();
        let timed_out = matches!(result, Err(DeadlineExceeded | ReviewExpired | DispatchUncertain));
        let readback = if timed_out {
            current().zip(anchor.as_ref()).and_then(|(grant, anchor)| {
                let (w, h) = crate::term_images::image_dimensions(attempt.png()?)?;
                let state = readback::inspect(self.platform.clone(), grant, anchor, w.max(h), attempt.png()?.to_vec());
                current().map(|_| state)
            })
        } else { None };
        let flags = self.trace_flags(&owner, &lease);
        let finished = self.with_session(&owner, &lease, |s| {
            if s.dispatching != Some(token) { return false; }
            s.dispatching = None;
            s.invalidate();
            if result.is_ok() {
                if let Some((action, digest)) = delivery {
                    s.visual.delivered(action, &digest);
                }
                s.record(TraceEventKind::VisualDispatch, "succeeded", flags);
            } else {
                s.record(TraceEventKind::VisualDispatch, "failed", flags);
                s.record(TraceEventKind::Refusal, "denied", flags);
            }
            s.visual.is_opted_in()
        });
        if (timed_out || matches!(result, Err(TakeoverDetected | TakeoverAfterDispatch))) && live.controller().lease_of(&owner).as_deref() == Some(&lease) {
            live.hold(&owner);
        }
        self.refresh_overlay();
        if let Err(error) = result && !(error == ViewChanged && successor.is_some()) {
            if completed > 0 || timed_out { mcp::forget_picture(); }
            if timed_out {
                return timeout(completed, samples.borrow().dispatched(completed), error, readback.filter(|_| finished == Some(true)));
            }
            let sent = samples.borrow().dispatched(completed);
            let mut data = json!({"ok":false,"completed_steps":completed,"reason":format!("{error:?}"),
                "dispatched":sent,"dispatch":if sent { "sent" } else { "not_confirmed" },
                "effect":if error == WindowGone { "gone" } else { "unverified" },
                "retryable":false,"next":if completed > 0 { "observe_only_do_not_repeat" } else { error.recovery() }});
            if finished == Some(true) { data["steps"] = json!(samples.borrow().effects); }
            return json!({"content":[{"type":"text","text":data.to_string()}],"isError":true});
        }
        if finished != Some(true) { return stopped(completed, "window_unavailable") }
        if let Some(mut reply) = successor {
            let Some(mut text) = message(&reply) else { return stopped(completed, "invalid_successor") };
            samples.borrow().receipt(&mut text, completed);
            if result == Err(ViewChanged) {
                // ok describes the new observation. The old plan ended early.
                text["completed"] = false.into();
                text["reason"] = "view_changed".into();
                text["next"] = ViewChanged.recovery().into();
            }
            reply["content"][0]["text"] = json!(text.to_string());
            return reply;
        }
        let text = json!({"ok":true,"completed_steps":completed,"dispatch":"none","dispatched":false,
            "effect":"unchanged","retryable":false});
        json!({"content":[{"type":"text","text":text.to_string()}],"isError":false})
    }

    /// A returned tree is a usable selector ticket. Local pixels never
    /// become a visual anchor. Only a delivered external image can do that.
    fn successor(&self, live: &Live, anchor: &SurfaceAnchor, current: &dyn Fn() -> Option<attended::LeaseFacts>, hover: bool, samples: &mut Samples)
        -> Result<(LiveSurface, Value), SurfaceError>
    {
        let id = anchor.window_id;
        let place = || -> Result<SurfaceRect, SurfaceError> {
            let p = self.platform.window_place(id).ok_or(WindowGone)?;
            let bounds = SurfaceRect { x: p.x, y: p.y, width: p.w, height: p.h };
            #[cfg(all(windows, feature = "windows-automation"))]
            let bounds = crate::screen::attended_visual::win_driver::window_points(bounds, anchor.scale_factor);
            Ok(bounds)
        };
        let bounds = place()?;
        if hover && bounds != anchor.bounds { return Err(BoundsMoved) }
        // Give delayed tooltips time to open while continuing to watch the shared window.
        let settle_ms = if hover { 750 } else { 300 };
        let start = std::time::Instant::now();
        while start.elapsed().as_millis() < settle_ms {
            current().ok_or(TakeoverAfterDispatch)?;
            if self.platform.standing() != Standing::Running { return Err(TakeoverAfterDispatch) }
            if place()? != bounds || self.platform.lent_app_in_front() != Some(true) { return Err(NotCalm) }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        let grant = current().ok_or(TakeoverAfterDispatch)?;
        if grant.generation != anchor.generation { return Err(GenerationMismatch) }
        let before = samples.before.as_ref().ok_or(FrameStale)?;
        let (w, h) = crate::term_images::image_dimensions(&samples.previous).ok_or(InvalidFrame)?;
        let mut retried = false;
        let (mut reply, mut body, hash) = loop {
            let reply = live.call(&grant.thread, &json!({"op":"preview"}));
            let body = message(&reply).ok_or(FrameStale)?;
            let frame = body["tree"]["frame"].as_str().ok_or(FrameStale)?;
            let grant = current().ok_or(TakeoverAfterDispatch)?;
            if grant.frame.as_deref() != Some(frame) || grant.generation != anchor.generation { return Err(FrameStale) }
            let png = readback::picture(self.platform.as_ref(), &grant, frame, w.max(h))?;
            let mut next = readback::State::read(&body["tree"]["root"]);
            next.incomplete |= body["tree"]["truncated"] == true;
            let changed = crate::screen::attended_visual::pixels(&png).ok_or(InvalidFrame)?
                != crate::screen::attended_visual::pixels(&samples.previous).ok_or(InvalidFrame)?;
            let effect = before.change(&next, changed);
            // Pixel noise may precede the real control transition. Repeat
            // only the read, never the driver action or an external image.
            if !retried && !before.incomplete && !next.incomplete && effect["status"] != "changed" {
                retried = true;
                std::thread::sleep(std::time::Duration::from_millis(100));
                current().ok_or(TakeoverAfterDispatch)?;
                continue;
            }
            samples.record(effect);
            break (reply, body, crate::sha256::hex(&png));
        };
        let frame = body["tree"]["frame"].as_str().ok_or(FrameStale)?.to_owned();
        if hover {
            let picture = live.call(&grant.thread, &json!({"op":"preview","frame":frame,"image":{"max_bytes":1048576}}));
            if let Some(mut data) = message(&picture).filter(|v| v["tree"]["frame"] == frame && v["tree_observation_id"] == body["observation_id"])
                && super::super::relay::successor_frame(&picture).is_some() {
                data["tree"] = body["tree"].take();
                body = data;
                reply = picture;
            } else {
                body["image_unavailable"] = true.into();
                body["next"] = "inspect_tree_or_request_new_visual_access".into();
            }
        }
        reply["content"][0]["text"] = json!(body.to_string());
        let (has_password_field, secure_input) = protection(id);
        let grant = current().ok_or(TakeoverAfterDispatch)?;
        if grant.frame.as_deref() != Some(frame.as_str()) || place()? != bounds { return Err(FrameStale) }
        let (display_id, scale_factor) = display(id, bounds).ok_or(DisplayChanged)?;
        let surface = SurfaceAnchor { window_id: id, bounds, display_id, scale_factor,
            generation: grant.generation, frame_sha256: hash };
        Ok((LiveSurface { current: Some(surface), has_password_field, secure_input,
            foreground: self.platform.lent_app_in_front() == Some(true), takeover: false,
            is_cursio_window: false, visual_opt_in: true, calm_ms: start.elapsed().as_millis() as u64 }, reply))
    }

    #[cfg(target_os = "macos")]
    fn dispatch_visual(&self, attempt: &mut VisualSession, anchor: &SurfaceAnchor,
                       current: impl Fn() -> Option<attended::LeaseFacts>,
                       capture: &mut dyn FnMut() -> Result<LiveSurface, SurfaceError>, completed: &mut usize,
                       samples: &std::cell::RefCell<Samples>) -> Result<(), SurfaceError> {
        use crate::screen::{tree::scene::{self, Scene}, attended_visual::mac_driver::SurfaceFacts};
        use crate::screen::attended_host::{mac, policy::calm::Calm};
        let id = anchor.window_id;
        let scene = Scene::observe(id).ok_or(NotForeground)?;
        let owner = Program { pid: scene.pid, started: Some(scene.started) };
        let mut quiet = Calm::new(scene, scene::hands());
        let start = std::time::Instant::now();
        loop {
            current().ok_or(TakeoverDetected)?;
            if quiet.sample(start.elapsed(), Scene::observe(id).as_ref(), scene::hands(),
                            self.platform.standing() == Standing::Running).map_err(|_| NotCalm)? { break; }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        let original = attempt.png().ok_or(FrameStale)?.to_vec();
        let approved = attempt.approved_view().ok_or(InvalidFrame)?;
        let facts = |advance: bool| {
            let grant = current().ok_or(TakeoverDetected)?;
            let hash = samples.borrow_mut().sample(self.platform.as_ref(), &grant, anchor, &original, &approved, advance)?;
            current().ok_or(TakeoverDetected)?;
            Ok(SurfaceFacts { generation: grant.generation, frame_sha256: hash, visual_opt_in: true,
                has_password_field: protection(id).0, calm_ms: start.elapsed().as_millis() as u64 })
        };
        let interrupted = || current().is_none();
        run(attempt, mac::surface_driver(anchor, owner, &facts).with_interruption(&interrupted), capture, completed)
    }

    #[cfg(all(windows, feature = "windows-automation"))]
    fn dispatch_visual(&self, attempt: &mut VisualSession, anchor: &SurfaceAnchor,
                       current: impl Fn() -> Option<attended::LeaseFacts>,
                       capture: &mut dyn FnMut() -> Result<LiveSurface, SurfaceError>, completed: &mut usize,
                       samples: &std::cell::RefCell<Samples>) -> Result<(), SurfaceError> {
        let id = anchor.window_id;
        let (hwnd, pid, origin, _, _, _) = platform::visual_target(id).ok_or(WindowGone)?;
        let original = attempt.png().ok_or(FrameStale)?.to_vec();
        let approved = attempt.approved_view().ok_or(InvalidFrame)?;
        let interrupted = || current().is_none() || self.platform.standing() != Standing::Running;
        let start = std::time::Instant::now();
        let mut sample = |advance: bool| {
            let grant = current().ok_or(TakeoverDetected)?;
            let (handle, process, at, display_id, scale_factor, password) = platform::visual_target(id).ok_or(WindowGone)?;
            if (handle, process, at) != (hwnd, pid, origin) { return Err(WindowMismatch); }
            let place = self.platform.window_place(id).ok_or(WindowGone)?;
            let bounds = SurfaceRect { x: place.x, y: place.y, width: place.w, height: place.h };
            let bounds = crate::screen::attended_visual::win_driver::window_points(bounds, scale_factor);
            let mut now = SurfaceAnchor { bounds, display_id, scale_factor, generation: grant.generation.clone(), ..anchor.clone() };
            if start.elapsed().as_millis() >= 300 {
                now.frame_sha256 = samples.borrow_mut().sample(self.platform.as_ref(), &grant, anchor, &original, &approved, advance)?;
            }
            Ok(LiveSurface { current: Some(now), is_cursio_window: pid == std::process::id(),
                secure_input: secure_desktop(), has_password_field: password, visual_opt_in: true,
                foreground: self.platform.lent_app_in_front() == Some(true), takeover: interrupted(),
                calm_ms: start.elapsed().as_millis() as u64 })
        };
        while start.elapsed().as_millis() < 300 {
            let now = sample(false)?;
            if now.takeover || !now.foreground || now.current.as_ref() != Some(anchor) { return Err(NotCalm); }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        run(attempt, platform::surface_driver(hwnd, pid, origin, &mut sample, &interrupted), capture, completed)
    }

    #[cfg(not(any(target_os = "macos", all(windows, feature = "windows-automation"))))]
    fn dispatch_visual(&self, _: &mut VisualSession, _: &SurfaceAnchor,
                       _: impl Fn() -> Option<attended::LeaseFacts>,
                       _: &mut dyn FnMut() -> Result<LiveSurface, SurfaceError>, _: &mut usize, _: &std::cell::RefCell<Samples>) -> Result<(), SurfaceError> {
        Err(DriverUnavailable)
    }
}

fn message(reply: &Value) -> Option<Value> {
    if reply["isError"] != false { return None }
    let body: Value = serde_json::from_str(reply["content"][0]["text"].as_str()?).ok()?;
    (body["ok"] == true).then_some(body)
}

fn timeout(completed: usize, sent: bool, error: SurfaceError, state: Option<Value>) -> Value {
    let mut reply = readback::timeout_reply(completed, error, state);
    let Some(mut text) = reply["content"][0]["text"].as_str().and_then(|s| serde_json::from_str::<Value>(s).ok()) else {
        return stopped(completed, "timeout");
    };
    text["dispatched"] = sent.into();
    // Completed steps remain acknowledged even if another step is in doubt.
    if sent { text["dispatch"] = "sent".into(); }
    reply["content"][0]["text"] = text.to_string().into();
    reply
}

pub(super) fn stopped(completed: usize, reason: &str) -> Value {
    let mut text = json!({"ok":false,"completed_steps":completed,"reason":reason,"next":"stop_unverified",
        "dispatched":completed > 0,"dispatch":if completed > 0 { "sent" } else { "not_sent" },
        "effect":"unverified","retryable":false});
    if completed > 0 {
        text["next"] = "observe_only_do_not_repeat".into();
    } else if matches!(reason, "window_unavailable" | "view_only_wait_for_control_then_preview_again") {
        text["next_step"] = crate::screen::attended_agent::visual::next_step("no_access");
    }
    json!({"content":[{"type":"text","text":text.to_string()}],"isError":true})
}

fn run(attempt: &mut VisualSession, driver: impl SurfaceDriver,
       capture: &mut dyn FnMut() -> Result<LiveSurface, SurfaceError>, completed: &mut usize) -> Result<(), SurfaceError> {
    let (mut review, action) = attempt.take_approved_plan()?;
    let token = review.token();
    let anchor = attempt.anchor().ok_or(FrameStale)?;
    let verify = action.needs_readback();
    let result = VisualExecutor::new(driver).execute_observed(&mut review, token, anchor, action, verify.then_some(capture));
    *completed = result.completed_steps;
    result.outcome?;
    if verify { result.successor.ok_or(FrameStale)?; }
    Ok(())
}

impl Live {
    fn visual_station(&self) -> Option<Arc<Station>> {
        let station = station_for_the_wait()?;
        let (_, _, active) = station.current_visual()?;
        std::ptr::eq(self, active.as_ref()).then_some(station)
    }

    pub fn visual_control_enabled(&self) -> bool {
        self.visual_station().is_some_and(|s| s.visual_control_enabled())
    }
    pub fn set_visual_control(&self, enabled: bool) {
        if let Some(s) = self.visual_station() { s.set_visual_control(enabled); }
    }
    pub fn pending_visual_review(&self) -> Option<ReviewSnapshot> {
        self.visual_station()?.pending_visual_review()
    }
    pub fn approve_visual_review(&self) -> Result<String, String> {
        self.visual_station().ok_or("Window unavailable")?.approve_visual_review()
    }
    pub fn approve_visual_token(&self, token: Token) -> Result<String, String> {
        self.visual_station().ok_or("Window unavailable")?.approve_visual_token(token)
    }
    pub fn reject_visual_review(&self) {
        if let Some(s) = self.visual_station() { s.reject_visual_review(); }
    }
    pub fn reject_visual_token(&self, token: Token) {
        if let Some(s) = self.visual_station() { s.reject_visual_token(token); }
    }
}

#[cfg(test)]
mod batch_tests {
    use super::*;
    use crate::screen::attended_visual::plan::Point;

    struct Driver(SurfaceAnchor, Arc<Mutex<Vec<String>>>);

    impl SurfaceDriver for Driver {
        fn observe(&mut self) -> Result<LiveSurface, SurfaceError> {
            Ok(LiveSurface { current: Some(self.0.clone()), is_cursio_window: false, secure_input: false,
                has_password_field: false, visual_opt_in: true, foreground: true, takeover: false, calm_ms: 300 })
        }
        fn takeover(&mut self) -> bool { false }
        fn type_text(&mut self, text: &str) -> Result<(), SurfaceError> {
            self.1.lock().unwrap().push(text.into());
            Ok(())
        }
        fn hover(&mut self, at: Point) -> Result<(), SurfaceError> {
            assert_eq!(at, (75.0, 150.0));
            self.1.lock().unwrap().push("move".into());
            Ok(())
        }
        fn click(&mut self, at: Point) -> Result<(), SurfaceError> {
            assert_eq!(at, (75.0, 150.0));
            self.1.lock().unwrap().push("click".into());
            Ok(())
        }
        fn double_click(&mut self, _: Point) -> Result<(), SurfaceError> { unreachable!() }
        fn drag(&mut self, from: Point, to: Point) -> Result<(), SurfaceError> {
            assert_eq!((from, to), ((75.0, 150.0), (150.0, 100.0)));
            self.1.lock().unwrap().push("drag".into());
            Ok(())
        }
        fn scroll(&mut self, _: Point, _: i32) -> Result<(), SurfaceError> { unreachable!() }
    }

    #[test]
    fn single_click_returns_the_fresh_ticket_but_pixels_cannot_confirm_it() {
        let mut samples = Samples { actions: vec![VisualAction::Click {
            at: crate::screen::attended_visual::plan::NormPoint { u: 0.25, v: 0.75 }
        }], before: None, previous: Vec::new(), frame: String::new(), effects: Vec::new() };
        let old = readback::State::read(&json!({"role":"Button","name":"Submit"}));
        let changed = readback::State::read(&json!({"role":"Button","name":"Submit","enabled":false}));
        for (next, pixels, effect) in [(&old, true, "unverified"), (&old, false, "unchanged"), (&changed, true, "changed")] {
            samples.effects.clear();
            samples.record(old.change(next, pixels));
            let mut text = json!({"tree":{"frame":"new"},"observation_id":"receipt"});
            samples.receipt(&mut text, 1);
            assert_eq!(text["dispatched"], true);
            assert_eq!(text["completed_steps"], 1);
            assert_eq!(text["effect"], effect);
            assert_eq!(text["steps"][0]["effect"], effect);
            assert_eq!(text["next_observation"]["frame"], "new");
            assert_eq!(text["retryable"], false);
        }
    }

    #[test]
    fn small_modal_also_interrupts_a_coordinate_plan() {
        let mut tree = json!({"evidence":{"frame":"next"},"tree":{"role":"AXWindow","children":[{"role":"AXSheet"}]}});
        assert_eq!(batch_frame(&tree), Err(ViewChanged));
        tree["tree"] = json!("[1] AXWindow enabled\n  [2] AXDialog enabled");
        assert_eq!(batch_frame(&tree), Err(ViewChanged));
        tree["tree"] = json!({"role":"AXTextField","value":"AXDialog"});
        assert_eq!(batch_frame(&tree).as_deref(), Ok("next"));
    }

    #[test]
    fn standalone_hover_and_click_each_require_a_same_window_successor() {
        for (kind, event) in [("hover", "move"), ("click", "click")] {
            standalone(kind, event);
        }
    }

    #[test]
    fn standalone_drag_and_text_never_repeat_when_the_readback_times_out() {
        standalone("drag", "drag");
        standalone("type_text", "Москва 42");
    }

    fn standalone(kind: &str, event: &str) {
        for error in [None, Some(BoundsMoved), Some(TakeoverDetected), Some(DeadlineExceeded)] {
            let anchor = SurfaceAnchor { window_id: 7, generation: "one".into(), display_id: 1, scale_factor: 1.0,
                bounds: SurfaceRect { x: 0., y: 0., width: 300., height: 200. }, frame_sha256: "ab".repeat(32) };
            let mut session = VisualSession::new(attended::Scope::Window, 7, "one".into());
            session.set_opt_in(true);
            session.set_verified_anchor(anchor.clone()).unwrap();
            let action = match kind {
                "type_text" => json!({"kind":kind,"text":event}),
                "drag" => json!({"kind":kind,"from":{"u":0.25,"v":0.75},"to":{"u":0.5,"v":0.5}}),
                _ => json!({"kind":kind,"at":{"u":0.25,"v":0.75}}),
            };
            let reply = mcp::visual_call(&mut session, &json!({"op":"propose","frame_sha256":anchor.frame_sha256,
                "action":action}));
            assert_eq!(message(&reply).unwrap()["pending"], true);
            let token = session.review(now_ms()).unwrap().token();
            session.approve_pending(token, now_ms()).unwrap();
            let sent = Arc::new(Mutex::new(Vec::new()));
            let mut next = Driver(SurfaceAnchor { frame_sha256: "cd".repeat(32), ..anchor.clone() }, sent.clone());
            let mut captures = 0;
            let mut steps = 0;
            let result = run(&mut session, Driver(anchor, sent.clone()), &mut || {
                captures += 1;
                assert_eq!(sent.lock().unwrap().as_slice(), [event]);
                if error == Some(DeadlineExceeded) { return Err(DeadlineExceeded) }
                let mut live = next.observe()?;
                if error == Some(BoundsMoved) { live.current.as_mut().unwrap().bounds.width += 1.0; }
                live.takeover = error == Some(TakeoverDetected);
                Ok(live)
            }, &mut steps);
            assert_eq!((steps, captures, result.err()), (1, 1, error));
            if error == Some(DeadlineExceeded) {
                let reply = timeout(steps, true, DeadlineExceeded, None);
                let body: Value = serde_json::from_str(reply["content"][0]["text"].as_str().unwrap()).unwrap();
                assert_eq!(body["dispatched"], true);
                assert_eq!(body["completed_steps"], 1);
                assert_eq!(body["effect"], "unverified");
                assert_eq!(body["retryable"], false);
                assert_eq!(run(&mut session, next, &mut || unreachable!(), &mut steps), Err(ReviewClosed));
                assert_eq!(sent.lock().unwrap().as_slice(), [event]);
            }
            assert!(session.review(now_ms()).is_none());
        }
    }

    #[test]
    fn approved_batch_captures_once_and_refuses_a_replaced_window() {
        for window in [7, 8] {
            let anchor = SurfaceAnchor { window_id: 7, generation: "one".into(), display_id: 1, scale_factor: 1.0,
                bounds: SurfaceRect { x: 0., y: 0., width: 300., height: 200. }, frame_sha256: "ab".repeat(32) };
            let mut session = VisualSession::new(attended::Scope::Window, 7, "one".into());
            session.set_opt_in(true);
            session.set_verified_anchor(anchor.clone()).unwrap();
            let reply = mcp::visual_call(&mut session, &json!({"op":"propose","frame_sha256":anchor.frame_sha256,
                "actions":[{"kind":"type_text","text":"first"},{"kind":"type_text","text":"second"}]}));
            assert_eq!(message(&reply).unwrap()["pending"], true);
            let token = session.review(now_ms()).unwrap().token();
            session.approve_pending(token, now_ms()).unwrap();
            let sent = Arc::new(Mutex::new(Vec::new()));
            let mut next = Driver(SurfaceAnchor { window_id: window, frame_sha256: "cd".repeat(32), ..anchor.clone() }, sent.clone());
            let mut captures = 0;
            let mut steps = 0;
            let result = run(&mut session, Driver(anchor, sent.clone()), &mut || {
                assert_eq!(sent.lock().unwrap().as_slice(), ["first", "second"]);
                captures += 1;
                next.observe()
            }, &mut steps);
            assert_eq!((steps, captures), (2, 1));
            assert_eq!(result, if window == 7 { Ok(()) } else { Err(WindowMismatch) });
            assert!(session.review(now_ms()).is_none());
        }
    }
}
