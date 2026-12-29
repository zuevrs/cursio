//! Strip actions for the current lease. Native dispatch runs on a worker without holding
//! the session lock, so that a stop, replacement or change of Thread can still interrupt it.
use super::*;
use crate::screen::attended_visual::{
    ReviewSnapshot, delivery::{SurfaceDriver, VisualExecutor}, plan::{LiveSurface, SurfaceError, SurfaceRect},
};
use SurfaceError::*;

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

impl Station {
    /// Read only the PNG already cleared for delivery. Never recapture the
    /// window or retain the recognized words in the session or its trace.
    pub(in crate::screen) fn ocr_hits(encoded: &str) -> Option<Value> {
        use crate::screen::{attended_agent::scoped, ocr};
        let png = crate::term_images::decode_base64(encoded.as_bytes())?;
        let hits = ocr::recognize_png(&png, 400).ok()?;
        let lines: Vec<_> = hits.into_iter()
            .filter(|h| !scoped::looks_secret(&h.text) && !scoped::says_secret(&h.text))
            .take(32)
            .map(|h| json!({
                "text": crate::graphemes::head(&h.text, 200),
                "x": h.x, "y": h.y, "width": h.width, "height": h.height, "confidence": h.confidence,
            })).collect();
        Some(Value::Array(lines))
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
        let waiting = self.with_session(&owner, &lease, |s| {
            let review = s.visual.review(now_ms()).filter(|r| r.token() == token).ok_or("Review closed")?;
            if !review.action().returns_picture() { return Ok(false) }
            let (_, send) = s.waiting.as_ref().filter(|(waiting, _)| *waiting == token).ok_or("Review closed")?;
            send.send(()).map_err(|_| "Review closed")?;
            Ok::<_, &str>(true)
        }).ok_or("Window unavailable")??;
        if waiting { return Ok("Approved".into()) }
        let reply = self.execute_visual(token, false);
        if reply["isError"] == false { Ok("Action sent".into()) } else { Err(reply["content"][0]["text"].to_string()) }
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
                // All steps went out. Clear the old comparison slot before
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
                let (surface, reply) = self.successor(&live, anchor, &current, hover)?;
                successor = Some(reply);
                Ok(surface)
            };
            self.dispatch_visual(&mut attempt, anchor, &current, &mut capture, &mut completed)
        })();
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
        if matches!(result, Err(TakeoverDetected | TakeoverAfterDispatch)) && live.controller().lease_of(&owner).as_deref() == Some(&lease) {
            live.hold(&owner);
        }
        self.refresh_overlay();
        if let Err(error) = result {
            if completed > 0 { mcp::forget_picture(); }
            return stopped(completed, &format!("{error:?}"));
        }
        if finished != Some(true) { return stopped(completed, "window_unavailable") }
        if let Some(mut reply) = successor {
            let Some(mut text) = message(&reply) else { return stopped(completed, "invalid_successor") };
            text["completed_steps"] = json!(completed);
            reply["content"][0]["text"] = json!(text.to_string());
            return reply;
        }
        let text = json!({"ok":true,"completed_steps":1});
        json!({"content":[{"type":"text","text":text.to_string()}],"isError":false})
    }

    /// Keep both reads on the authenticated tool lane. The bounded image request
    /// checks the new tree reference and applies the same masks and image budget.
    fn successor(&self, live: &Live, anchor: &SurfaceAnchor, current: &dyn Fn() -> Option<attended::LeaseFacts>, hover: bool)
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
        let tree = message(&live.call(&grant.thread, &json!({"op":"preview"}))).ok_or(FrameStale)?;
        let frame = tree["tree"]["frame"].as_str().ok_or(FrameStale)?;
        if current().ok_or(TakeoverAfterDispatch)?.frame.as_deref() != Some(frame) { return Err(FrameStale) }
        let mut reply = live.call(&grant.thread, &json!({"op":"preview","frame":frame,"image":{"max_bytes":1048576}}));
        let picture = super::super::relay::successor_frame(&reply).ok_or(InvalidFrame)?;
        let mut body = message(&reply).ok_or(InvalidFrame)?;
        if picture.id != frame || !body["observation_id"].is_string() { return Err(FrameStale) }
        let hash = crate::sha256::hex(&picture.png);
        body["frame_sha256"] = json!(hash);
        body["tree"] = tree["tree"].clone();
        reply["content"][0]["text"] = json!(body.to_string());
        let (has_password_field, secure_input) = protection(id);
        let grant = current().ok_or(TakeoverAfterDispatch)?;
        if grant.frame.as_deref() != Some(frame) || place()? != bounds { return Err(FrameStale) }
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
                       capture: &mut dyn FnMut() -> Result<LiveSurface, SurfaceError>, completed: &mut usize) -> Result<(), SurfaceError> {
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
        let (width, height) = crate::term_images::image_dimensions(&original).ok_or(InvalidFrame)?;
        let side = width.max(height);
        let facts = || {
            let grant = current().ok_or(TakeoverDetected)?;
            if grant.generation != anchor.generation { return Err(GenerationMismatch); }
            let reply = self.platform.call(&json!({"v":1,"op":"preview","thread":grant.thread,"lease":grant.id,
                "window":grant.window,"generation":grant.generation,"frame":grant.frame,
                "image":{"max_side":side,"max_bytes":1048576}}));
            if reply["ok"] != true { return Err(FrameStale); }
            let encoded = reply.pointer("/evidence/image/data").and_then(Value::as_str).ok_or(FrameStale)?;
            let png = crate::term_images::decode_base64(encoded.as_bytes()).ok_or(InvalidFrame)?;
            // Capture metadata can change while every pixel stays the same.
            if png != original {
                use crate::screen::attended_visual::pixels;
                if pixels(&png).ok_or(InvalidFrame)? != pixels(&original).ok_or(InvalidFrame)? { return Err(FrameStale); }
            }
            current().ok_or(TakeoverDetected)?;
            Ok(SurfaceFacts { generation: grant.generation, frame_sha256: anchor.frame_sha256.clone(), visual_opt_in: true,
                has_password_field: protection(id).0, calm_ms: start.elapsed().as_millis() as u64 })
        };
        let interrupted = || current().is_none();
        run(attempt, mac::surface_driver(anchor, owner, &facts).with_interruption(&interrupted), capture, completed)
    }

    #[cfg(all(windows, feature = "windows-automation"))]
    fn dispatch_visual(&self, attempt: &mut VisualSession, anchor: &SurfaceAnchor,
                       current: impl Fn() -> Option<attended::LeaseFacts>,
                       capture: &mut dyn FnMut() -> Result<LiveSurface, SurfaceError>, completed: &mut usize) -> Result<(), SurfaceError> {
        let id = anchor.window_id;
        let (hwnd, pid, origin, _, _, _) = platform::visual_target(id).ok_or(WindowGone)?;
        let (width, height) = crate::term_images::image_dimensions(attempt.png().ok_or(FrameStale)?).ok_or(InvalidFrame)?;
        let side = width.max(height);
        let interrupted = || current().is_none() || self.platform.standing() != Standing::Running;
        let start = std::time::Instant::now();
        let mut sample = || {
            let grant = current().ok_or(TakeoverDetected)?;
            let (handle, process, at, display_id, scale_factor, password) = platform::visual_target(id).ok_or(WindowGone)?;
            if (handle, process, at) != (hwnd, pid, origin) { return Err(WindowMismatch); }
            let place = self.platform.window_place(id).ok_or(WindowGone)?;
            let bounds = SurfaceRect { x: place.x, y: place.y, width: place.w, height: place.h };
            let bounds = crate::screen::attended_visual::win_driver::window_points(bounds, scale_factor);
            if start.elapsed().as_millis() >= 300 {
                // A tree preview would replace the approved frame. Recapture against its existing ticket instead.
                let reply = self.platform.call(&json!({"v":1,"op":"preview","scope":"window","thread":grant.thread,
                    "lease":grant.id,"window":grant.window,"generation":grant.generation,"frame":grant.frame,
                    "image":{"max_side":side,"max_bytes":1048576}}));
                if reply["ok"] != true || reply["evidence"]["frame"].as_str() != grant.frame.as_deref() {
                    return Err(FrameStale);
                }
                let encoded = reply.pointer("/evidence/image/data").and_then(Value::as_str).ok_or(FrameStale)?;
                let png = crate::term_images::decode_base64(encoded.as_bytes()).ok_or(InvalidFrame)?;
                if crate::sha256::hex(&png) != anchor.frame_sha256 { return Err(FrameStale); }
            }
            let now = SurfaceAnchor { bounds, display_id, scale_factor, generation: grant.generation, ..anchor.clone() };
            Ok(LiveSurface { current: Some(now), is_cursio_window: pid == std::process::id(),
                secure_input: secure_desktop(), has_password_field: password, visual_opt_in: true,
                foreground: self.platform.lent_app_in_front() == Some(true), takeover: interrupted(),
                calm_ms: start.elapsed().as_millis() as u64 })
        };
        while start.elapsed().as_millis() < 300 {
            let now = sample()?;
            if now.takeover || !now.foreground || now.current.as_ref() != Some(anchor) { return Err(NotCalm); }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        run(attempt, platform::surface_driver(hwnd, pid, origin, &mut sample, &interrupted), capture, completed)
    }

    #[cfg(not(any(target_os = "macos", all(windows, feature = "windows-automation"))))]
    fn dispatch_visual(&self, _: &mut VisualSession, _: &SurfaceAnchor,
                       _: impl Fn() -> Option<attended::LeaseFacts>,
                       _: &mut dyn FnMut() -> Result<LiveSurface, SurfaceError>, _: &mut usize) -> Result<(), SurfaceError> {
        Err(DriverUnavailable)
    }
}

fn message(reply: &Value) -> Option<Value> {
    if reply["isError"] != false { return None }
    let body: Value = serde_json::from_str(reply["content"][0]["text"].as_str()?).ok()?;
    (body["ok"] == true).then_some(body)
}

pub(super) fn stopped(completed: usize, reason: &str) -> Value {
    let text = json!({"ok":false,"completed_steps":completed,"reason":reason,"next":"stop_unverified"});
    json!({"content":[{"type":"text","text":text.to_string()}],"isError":true})
}

fn run(attempt: &mut VisualSession, mut driver: impl SurfaceDriver,
       capture: &mut dyn FnMut() -> Result<LiveSurface, SurfaceError>, completed: &mut usize) -> Result<(), SurfaceError> {
    if attempt.review(now_ms()).is_some_and(|r| r.action().returns_picture()) {
        let (mut review, action) = attempt.take_approved_plan()?;
        let token = review.token();
        let anchor = attempt.anchor().ok_or(FrameStale)?;
        let result = VisualExecutor::new(driver).execute_observed(&mut review, token, anchor, action, Some(capture));
        *completed = result.completed_steps;
        result.outcome?;
        result.successor.ok_or(FrameStale)?;
        return Ok(());
    }
    let first = driver.observe()?;
    attempt.dispatch_approved(&mut VisualExecutor::new(driver), &first, now_ms())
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
        fn click(&mut self, _: Point) -> Result<(), SurfaceError> { unreachable!() }
        fn double_click(&mut self, _: Point) -> Result<(), SurfaceError> { unreachable!() }
        fn drag(&mut self, _: Point, _: Point) -> Result<(), SurfaceError> { unreachable!() }
        fn scroll(&mut self, _: Point, _: i32) -> Result<(), SurfaceError> { unreachable!() }
    }

    #[test]
    fn standalone_hover_moves_only_and_accepts_one_same_window_successor() {
        for error in [None, Some(BoundsMoved), Some(TakeoverDetected)] {
            let anchor = SurfaceAnchor { window_id: 7, generation: "one".into(), display_id: 1, scale_factor: 1.0,
                bounds: SurfaceRect { x: 0., y: 0., width: 300., height: 200. }, frame_sha256: "ab".repeat(32) };
            let mut session = VisualSession::new(attended::Scope::Window, 7, "one".into());
            session.set_opt_in(true);
            session.set_verified_anchor(anchor.clone()).unwrap();
            let reply = mcp::visual_call(&mut session, &json!({"op":"propose","frame_sha256":anchor.frame_sha256,
                "action":{"kind":"hover","at":{"u":0.25,"v":0.75}}}));
            assert_eq!(message(&reply).unwrap()["pending"], true);
            let token = session.review(now_ms()).unwrap().token();
            session.approve_pending(token, now_ms()).unwrap();
            let sent = Arc::new(Mutex::new(Vec::new()));
            let mut next = Driver(SurfaceAnchor { frame_sha256: "cd".repeat(32), ..anchor.clone() }, sent.clone());
            let mut captures = 0;
            let mut steps = 0;
            let result = run(&mut session, Driver(anchor, sent.clone()), &mut || {
                captures += 1;
                assert_eq!(sent.lock().unwrap().as_slice(), ["move"]);
                let mut live = next.observe()?;
                if error == Some(BoundsMoved) { live.current.as_mut().unwrap().bounds.width += 1.0; }
                live.takeover = error == Some(TakeoverDetected);
                Ok(live)
            }, &mut steps);
            assert_eq!((steps, captures, result.err()), (1, 1, error));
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
