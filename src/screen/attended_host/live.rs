//! Strip actions for the current lease. Native dispatch runs on a worker without holding
//! the session lock, so that a stop, replacement or change of Thread can still interrupt it.
use super::*;
use crate::screen::attended_visual::{
    ReviewSnapshot, delivery::{SurfaceDriver, VisualExecutor}, plan::{SurfaceError, SurfaceRect},
    review::{Token, now_ms},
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

#[cfg(all(target_os = "macos", not(test)))]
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

#[cfg(all(windows, feature = "windows-automation", not(test)))]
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

#[cfg(any(test, not(any(target_os = "macos", all(windows, feature = "windows-automation")))))]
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

    pub(crate) fn visual_control_enabled(&self) -> bool {
        self.current_visual().and_then(|(owner, lease, _)| self.with_session(&owner, &lease, |s| s.visual.is_opted_in()))
            .unwrap_or(false)
    }

    pub(crate) fn set_visual_control(&self, enabled: bool) {
        let Some((owner, lease, _)) = self.current_visual() else { return };
        self.with_session(&owner, &lease, |s| {
            if !enabled { s.invalidate(); }
            s.visual.set_opt_in(enabled);
        });
        self.refresh_overlay();
    }

    pub(crate) fn pending_visual_review(&self) -> Option<ReviewSnapshot> {
        let (owner, lease, _) = self.current_visual()?;
        self.with_session(&owner, &lease, |s| {
            let now = now_ms();
            let review = s.visual.review(now).filter(|r| r.pending(now))?;
            Some(ReviewSnapshot { summary: review.summary().to_owned(), action: review.action(),
                deadline_ms: review.deadline_ms(), token: review.token() })
        })?
    }

    pub(crate) fn reject_visual_review(&self) {
        if let Some(review) = self.pending_visual_review() { self.reject_visual_token(review.token); }
    }

    pub(crate) fn reject_visual_token(&self, token: Token) {
        let Some((owner, lease, _)) = self.current_visual() else { return };
        let flags = self.trace_flags(&owner, &lease);
        self.with_session(&owner, &lease, |s| {
            if s.visual.reject_pending(token).is_ok() { s.record(TraceEventKind::VisualApprove, "denied", flags); }
        });
        self.refresh_overlay();
    }

    pub(crate) fn approve_visual_review(&self) -> Result<String, String> {
        let review = self.pending_visual_review().ok_or("No pending visual action")?;
        self.approve_visual_token(review.token)
    }

    pub(crate) fn approve_visual_token(&self, token: Token) -> Result<String, String> {
        let (owner, lease, live) = self.current_visual().ok_or("Window unavailable")?;
        let flags = self.trace_flags(&owner, &lease);
        let mut attempt = self.with_session(&owner, &lease, |s| {
            if !s.can_act || s.dispatching.is_some() || s.frame.is_none() { return Err(ApprovalRequired); }
            s.visual.approve_pending(token, now_ms())?;
            let attempt = s.visual.take_attempt()?;
            s.dispatching = Some(token);
            s.record(TraceEventKind::VisualApprove, "allowed", flags);
            Ok(attempt)
        }).ok_or("Window unavailable")?.map_err(|e| format!("Cannot approve visual action ({e:?})"))?;
        self.refresh_overlay();
        let action = attempt.review(now_ms()).map(|r| r.action());
        let anchor = attempt.anchor().cloned();
        let digest = attempt.state_hash().map(str::to_owned);
        let current = || {
            let facts = live.controller().lease_facts(&owner)?;
            if facts.id != lease || facts.paused || facts.authority != attended::Authority::Do
                || facts.scope != attended::Scope::Window || facts.frame.is_none() { return None; }
            self.with_session(&owner, &lease, |s| {
                (s.dispatching == Some(token) && s.frame == facts.frame && s.visual.is_opted_in()).then_some(facts)
            })?
        };
        let result = (|| {
            let anchor = anchor.as_ref().ok_or(FrameStale)?;
            current().ok_or(OptInRequired)?;
            if self.platform.lent_app_in_front() == Some(false) {
                live.hand_over(&owner).map_err(|_| NotForeground)?;
            }
            self.dispatch_visual(&mut attempt, anchor, current)
        })();
        let flags = self.trace_flags(&owner, &lease);
        self.with_session(&owner, &lease, |s| {
            if s.dispatching != Some(token) { return; }
            s.dispatching = None;
            s.invalidate();
            if result.is_ok() {
                if let (Some(action), Some(digest)) = (action, digest) {
                    s.visual.delivered(action, &digest);
                }
                s.record(TraceEventKind::VisualDispatch, "succeeded", flags);
            } else {
                s.record(TraceEventKind::VisualDispatch, "failed", flags);
                s.record(TraceEventKind::Refusal, "denied", flags);
            }
        });
        if matches!(result, Err(TakeoverDetected | TakeoverAfterDispatch)) && live.controller().lease_of(&owner).as_deref() == Some(&lease) {
            live.hold(&owner);
        }
        self.refresh_overlay();
        result.map(|_| "Action sent".to_string()).map_err(|e| format!("Visual action stopped ({e:?})"))
    }

    #[cfg(target_os = "macos")]
    fn dispatch_visual(&self, attempt: &mut VisualSession, anchor: &SurfaceAnchor,
                       current: impl Fn() -> Option<attended::LeaseFacts>) -> Result<(), SurfaceError> {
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
        run(attempt, mac::surface_driver(anchor, owner, &facts))
    }

    #[cfg(all(windows, feature = "windows-automation"))]
    fn dispatch_visual(&self, attempt: &mut VisualSession, anchor: &SurfaceAnchor,
                       current: impl Fn() -> Option<attended::LeaseFacts>) -> Result<(), SurfaceError> {
        use crate::screen::attended_visual::plan::LiveSurface;
        let id = anchor.window_id;
        let (hwnd, pid, origin, _, _, _) = platform::visual_target(id).ok_or(WindowGone)?;
        let interrupted = || current().is_none() || self.platform.standing() != Standing::Running;
        let start = std::time::Instant::now();
        let mut sample = || {
            let grant = current().ok_or(TakeoverDetected)?;
            let (handle, process, at, display_id, scale_factor, password) = platform::visual_target(id).ok_or(WindowGone)?;
            if (handle, process, at) != (hwnd, pid, origin) { return Err(WindowMismatch); }
            let place = self.platform.window_place(id).ok_or(WindowGone)?;
            let bounds = SurfaceRect { x: place.x, y: place.y, width: place.w, height: place.h };
            if start.elapsed().as_millis() >= 300 {
                let reply = self.platform.call(&json!({"v":1,"op":"preview","scope":"window","thread":grant.thread,
                    "lease":grant.id,"window":grant.window,"generation":grant.generation}));
                if reply["ok"] != true || reply["evidence"]["frame"].as_str() != grant.frame.as_deref() {
                    return Err(FrameStale);
                }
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
        run(attempt, platform::surface_driver(hwnd, pid, origin, &mut sample, &interrupted))
    }

    #[cfg(not(any(target_os = "macos", all(windows, feature = "windows-automation"))))]
    fn dispatch_visual(&self, _: &mut VisualSession, _: &SurfaceAnchor,
                       _: impl Fn() -> Option<attended::LeaseFacts>) -> Result<(), SurfaceError> {
        Err(DriverUnavailable)
    }
}

fn run(attempt: &mut VisualSession, mut driver: impl SurfaceDriver) -> Result<(), SurfaceError> {
    let first = driver.observe()?;
    attempt.dispatch_approved(&mut VisualExecutor::new(driver), &first, now_ms())
}

impl Live {
    fn visual_station(&self) -> Option<Arc<Station>> {
        let station = station_for_the_wait()?;
        let (_, _, active) = station.current_visual()?;
        std::ptr::eq(self, active.as_ref()).then_some(station)
    }

    pub(crate) fn visual_control_enabled(&self) -> bool {
        self.visual_station().is_some_and(|s| s.visual_control_enabled())
    }
    pub(crate) fn set_visual_control(&self, enabled: bool) {
        if let Some(s) = self.visual_station() { s.set_visual_control(enabled); }
    }
    pub(crate) fn pending_visual_review(&self) -> Option<ReviewSnapshot> {
        self.visual_station()?.pending_visual_review()
    }
    pub(crate) fn approve_visual_review(&self) -> Result<String, String> {
        self.visual_station().ok_or("Window unavailable")?.approve_visual_review()
    }
    pub(crate) fn approve_visual_token(&self, token: Token) -> Result<String, String> {
        self.visual_station().ok_or("Window unavailable")?.approve_visual_token(token)
    }
    pub(crate) fn reject_visual_review(&self) {
        if let Some(s) = self.visual_station() { s.reject_visual_review(); }
    }
    pub(crate) fn reject_visual_token(&self, token: Token) {
        if let Some(s) = self.visual_station() { s.reject_visual_token(token); }
    }
}
