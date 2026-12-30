//! One host-owned session per lease. A new lease always needs a new opt-in.
use super::frame_gate::{FrameGate, LumaFrame};
use super::guards::{ProgressGuard, RepeatGuard};
use super::canvas::{AnnotationScene, AnnotationShape};
use super::delivery::{SurfaceDriver, VisualExecutor};
use super::plan::{VisualAction, LiveSurface, SurfaceAnchor, SurfaceError, validate_anchor};
use super::review::{Token, VisualReview};
use crate::screen::{attended::Scope, attended_agent::visual::Proposal};
use SurfaceError::*;

pub struct VisualSession {
    scope: Scope,
    window_id: u32,
    generation: String,
    visual_opt_in: bool,
    anchor: Option<SurfaceAnchor>,
    review: Option<VisualReview>,
    scene: AnnotationScene,
    png: Option<std::sync::Arc<Vec<u8>>>,
    state_hash: Option<String>,
    gate: FrameGate,
    progress: ProgressGuard,
    repeat: RepeatGuard,
}

impl VisualSession {
    pub fn new(scope: Scope, window_id: u32, generation: String) -> Self {
        Self {
            scope, window_id, generation, visual_opt_in: false, anchor: None,
            review: None, scene: AnnotationScene::default(), png: None,
            state_hash: None, gate: FrameGate::default(), progress: ProgressGuard::default(), repeat: RepeatGuard::default(),
        }
    }

    pub fn is_window(&self) -> bool { self.scope == Scope::Window }
    pub fn is_opted_in(&self) -> bool { self.visual_opt_in }
    pub fn anchor(&self) -> Option<&SurfaceAnchor> { self.anchor.as_ref() }
    pub fn annotations(&self) -> &AnnotationScene { &self.scene }

    pub fn set_opt_in(&mut self, enabled: bool) {
        self.visual_opt_in = enabled && self.is_window() && self.window_id != 0 && !self.generation.trim().is_empty();
        if !self.visual_opt_in {
            self.invalidate_frame();
            crate::screen::attended_agent::mcp::forget_picture();
            self.gate = FrameGate::default();
            self.progress = ProgressGuard::default();
            self.repeat = RepeatGuard::default();
        }
    }

    /// A hold destroys the preview and approval, but only revocation ends consent.
    pub(crate) fn suspend(&mut self) {
        self.invalidate_frame();
        self.gate = FrameGate::default();
        crate::screen::attended_agent::mcp::forget_picture();
    }

    pub fn on_pause_or_stop(&mut self) { self.set_opt_in(false); }
    pub fn on_thread_switch(&mut self) { self.set_opt_in(false); }
    pub fn on_takeover(&mut self) { self.set_opt_in(false); }

    // Dispatch invalidates approval evidence before the next capture. Keep the comparison
    // baseline until consent ends so that a blink after delivery still counts as ineffective.
    pub fn invalidate_frame(&mut self) {
        self.png = None;
        self.state_hash = None;
        self.anchor = None;
        self.review = None;
        self.scene.clear();
    }

    /// The host computes the digest from the verified PNG. Failed captures must invalidate the old frame too.
    #[cfg(any(test, test_support))]
    pub fn set_verified_anchor(&mut self, anchor: SurfaceAnchor) -> Result<(), SurfaceError> {
        self.bind(anchor, None)
    }

    fn bind(&mut self, anchor: SurfaceAnchor, frame: Option<LumaFrame>) -> Result<(), SurfaceError> {
        if !self.is_opted_in() { return Err(OptInRequired); }
        if self.anchor.as_ref() == Some(&anchor) { return Ok(()); }
        self.invalidate_frame();
        anchor.check()?;
        if anchor.window_id != self.window_id { return Err(WindowMismatch); }
        if anchor.generation != self.generation { return Err(GenerationMismatch); }
        let digest = match frame {
            Some(frame) => self.gate.observe(frame, None).0.to_owned(),
            None => {
                self.gate = FrameGate::default();
                anchor.frame_sha256.clone()
            }
        };
        if self.progress.observe(&digest) {
            self.on_pause_or_stop();
            return Err(NotCalm);
        }
        self.state_hash = Some(digest);
        self.anchor = Some(anchor);
        Ok(())
    }

    pub fn retain_frame(&mut self, anchor: SurfaceAnchor, png: std::sync::Arc<Vec<u8>>) -> Result<(), SurfaceError> {
        if crate::sha256::hex(&png) != anchor.frame_sha256 {
            self.invalidate_frame();
            return Err(InvalidFrame);
        }
        let frame = super::pixels(&png).and_then(|(w, h, rgba)| LumaFrame::surface(&anchor, w, h, &rgba));
        self.bind(anchor, frame)?;
        self.png = Some(png);
        Ok(())
    }

    pub fn state_hash(&self) -> Option<&str> { self.state_hash.as_deref() }

    pub(in crate::screen) fn approved_view(&self) -> Option<std::sync::Arc<LumaFrame>> {
        self.gate.latest().cloned()
    }

    pub fn png(&self) -> Option<&[u8]> { self.png.as_deref().map(Vec::as_slice) }

    pub fn review(&self, now_ms: u64) -> Option<&VisualReview> {
        self.review.as_ref().filter(|review| !review.is_expired(now_ms))
    }

    /// Validate a Point-mode request on a disposable session. It cannot
    /// leave an executable review, even if the user later grants control.
    pub(in crate::screen) fn requested_step(&self, args: &serde_json::Value, now: u64) -> Option<String> {
        use VisualAction::*;
        if !self.is_opted_in() || args["op"] != "propose" || self.review(now).is_some() { return None }
        let mut check = Self::new(self.scope, self.window_id, self.generation.clone());
        check.set_opt_in(true);
        check.bind(self.anchor.clone()?, None).ok()?;
        let _ = super::mcp_route::route_visual_call(&mut check, args, now);
        let action = check.review(now)?.action();
        let first = match &action { Batch(batch) => batch.actions.first()?, single => single };
        let point = |p: &super::plan::NormPoint| format!("{:.1}% × {:.1}%", p.u * 100., p.v * 100.);
        Some(match first {
            Click { at } => format!("click {}", point(at)),
            DoubleClick { at } => format!("double-click {}", point(at)),
            Hover { at } => format!("hover {}", point(at)),
            Scroll { at, delta_y } => format!("scroll {delta_y} ({})", point(at)),
            Drag { from, to } => format!("drag {} → {}", point(from), point(to)),
            TypeText { .. } => tr!("Insert text").to_string(),
            Key { key, modifiers } => modifiers.iter().chain(std::iter::once(key)).cloned().collect::<Vec<_>>().join("+"),
            Wait { ms } => format!("{ms} ms"),
            Batch(_) => return None,
        })
    }

    pub(super) fn propose(&mut self, proposal: Proposal, summary: &str, now_ms: u64) -> Result<(), SurfaceError> {
        if !self.is_opted_in() { return Err(OptInRequired); }
        if self.review(now_ms).is_some() { return Err(ReviewMismatch); }
        let review = proposal.prepare(self.anchor.clone().ok_or(FrameStale)?, summary)?;
        if review.is_expired(now_ms) { return Err(ReviewExpired); }
        if self.repeat.blocks(review.payload()) { return Err(NotCalm); }
        // The new review is the only target highlighted during approval.
        self.scene.clear();
        self.review = Some(review);
        Ok(())
    }

    pub(super) fn annotate(&mut self, shape: Option<AnnotationShape>) -> Result<(), SurfaceError> {
        if !self.is_opted_in() { return Err(OptInRequired); }
        if let Some(shape) = shape {
            self.scene.append_annotations(self.anchor.as_ref().ok_or(FrameStale)?.bounds, vec![shape])?;
        } else {
            self.scene.clear();
        }
        Ok(())
    }

    pub fn approve_pending(&mut self, token: Token, now_ms: u64) -> Result<(), SurfaceError> {
        let result = self.review.as_mut().ok_or(ReviewClosed)?.approve(token, now_ms);
        if result == Err(ReviewExpired) { self.review = None; }
        result
    }

    pub fn reject_pending(&mut self, token: Token) -> Result<(), SurfaceError> {
        self.review.as_mut().ok_or(ReviewClosed)?.reject(token)?;
        self.review = None;
        Ok(())
    }

    pub fn delivered(&mut self, action: super::plan::VisualAction, digest: &str) {
        // The relay must deliver the first post-action capture to the host for verification.
        crate::screen::attended_agent::mcp::picture_delivered();
        self.progress.sent(digest);
        self.repeat.sent(action);
    }

    /// Move only the approved attempt out of the session. Native callbacks must be able to
    /// check the lease and handle stop events without waiting for the driver.
    pub fn take_attempt(&mut self) -> Result<Self, SurfaceError> {
        if self.review.is_none() || self.anchor.is_none() || self.png.is_none() { return Err(FrameStale); }
        let mut attempt = Self::new(self.scope, self.window_id, self.generation.clone());
        attempt.set_opt_in(self.visual_opt_in);
        attempt.gate = self.gate.clone();
        attempt.anchor = self.anchor.take();
        attempt.png = self.png.take();
        attempt.state_hash = self.state_hash.take();
        attempt.review = self.review.take();
        self.invalidate_frame();
        Ok(attempt)
    }

    /// Keep the exact approved payload with its single-use token. The badge redacts typed text.
    pub(in crate::screen) fn take_approved_plan(&mut self) -> Result<(VisualReview, VisualAction), SurfaceError> {
        if !self.is_opted_in() { return Err(OptInRequired); }
        let review = self.review.take().ok_or(ReviewClosed)?;
        let now = super::review::now_ms();
        if review.is_expired(now) { return Err(ReviewExpired); }
        if review.pending(now) { return Err(ApprovalRequired); }
        let action = review.payload().clone();
        Ok((review, action))
    }

    /// Consume even on a failed preflight. Delivery can change the window before returning an error.
    pub fn dispatch_approved<D: SurfaceDriver>(&mut self, executor: &mut VisualExecutor<D>, live: &LiveSurface,
                                               now_ms: u64) -> Result<(), SurfaceError> {
        if live.takeover {
            self.on_takeover();
            return Err(TakeoverDetected);
        }
        if !self.is_opted_in() { return Err(OptInRequired); }
        let review = self.review.as_ref().ok_or(ReviewClosed)?;
        if review.pending(now_ms) { return Err(ApprovalRequired); }
        let mut review = self.review.take().ok_or(ReviewClosed)?;
        if review.is_expired(now_ms) { return Err(ReviewExpired); }
        let anchor = self.anchor.take().ok_or(FrameStale)?;
        self.png = None;
        self.scene.clear();
        validate_anchor(&anchor, live)?;
        let token = review.token();
        let action = review.action();
        let payload = review.payload().clone();
        let result = executor.execute(&mut review, token, &anchor, payload);
        let digest = self.state_hash.take().unwrap_or(anchor.frame_sha256);
        if result.is_ok() { self.delivered(action, &digest); }
        if matches!(result, Err(TakeoverDetected | TakeoverAfterDispatch)) { self.on_takeover(); }
        result
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use super::super::plan::{NormPoint, Point, SurfaceRect};
    use super::super::review::now_ms;
    use super::super::mcp_route::route_visual_call;
    use serde_json::json;

    pub(in crate::screen::attended_visual) fn anchor() -> SurfaceAnchor {
        SurfaceAnchor {
            window_id: 7, generation: "one".into(), frame_sha256: "ab".repeat(32), display_id: 3, scale_factor: 2.0,
            bounds: SurfaceRect { x: -300.0, y: 20.0, width: 200.0, height: 100.0 },
        }
    }

    pub(in crate::screen::attended_visual) fn ready() -> VisualSession {
        let mut session = VisualSession::new(Scope::Window, 7, "one".into());
        session.set_opt_in(true);
        session.set_verified_anchor(anchor()).unwrap();
        session
    }

    #[test]
    fn point_proposal_never_leaves_a_dispatchable_review() {
        let session = ready();
        let mut input = json!({"op":"propose","frame_sha256":anchor().frame_sha256,"action":{"kind":"type_text","text":"private"}});
        assert!(!session.requested_step(&input, now_ms()).unwrap().contains("private"));
        assert!(session.review(now_ms()).is_none());
        input["frame_sha256"] = json!("cd".repeat(32));
        assert!(session.requested_step(&input, now_ms()).is_none());
    }

    fn live() -> LiveSurface {
        LiveSurface {
            current: Some(anchor()), is_cursio_window: false, secure_input: false, has_password_field: false,
            visual_opt_in: true, foreground: true, takeover: false, calm_ms: 300,
        }
    }

    struct Driver<'a>(&'a mut usize, bool);

    impl SurfaceDriver for Driver<'_> {
        fn observe(&mut self) -> Result<LiveSurface, SurfaceError> {
            Ok(LiveSurface { secure_input: self.1, ..live() })
        }
        fn takeover(&mut self) -> bool { false }
        fn click(&mut self, at: Point) -> Result<(), SurfaceError> {
            assert_eq!(at, (-200.0, 70.0));
            *self.0 += 1;
            Ok(())
        }
        fn double_click(&mut self, _: Point) -> Result<(), SurfaceError> { unreachable!() }
        fn drag(&mut self, _: Point, _: Point) -> Result<(), SurfaceError> { unreachable!() }
        fn scroll(&mut self, _: Point, _: i32) -> Result<(), SurfaceError> { unreachable!() }
    }

    fn request(session: &mut VisualSession) -> Token {
        let input = json!({"op":"propose","frame_sha256":anchor().frame_sha256,"action":{"kind":"click","at":{"u":0.5,"v":0.5}}});
        assert_eq!(route_visual_call(session, &input, now_ms())["pending"], true);
        session.review(now_ms()).unwrap().token()
    }

    #[test]
    fn one_approval_allows_one_attempt_and_both_observations_must_pass() {
        for (stale, secure, expected) in [(false, false, Ok(())), (true, false, Err(FrameStale)),
                                          (false, true, Err(PasswordFieldActive))] {
            let mut session = ready();
            let token = request(&mut session);
            let mut clicks = 0;
            let mut executor = VisualExecutor::new(Driver(&mut clicks, secure));
            let mut surface = live();
            if stale { surface.current.as_mut().unwrap().frame_sha256 = "cd".repeat(32); }
            assert_eq!(session.dispatch_approved(&mut executor, &surface, now_ms()), Err(ApprovalRequired));
            session.approve_pending(token, now_ms()).unwrap();
            assert_eq!(session.dispatch_approved(&mut executor, &surface, now_ms()), expected);
            assert_eq!(session.dispatch_approved(&mut executor, &live(), now_ms()), Err(ReviewClosed));
            assert_eq!(clicks, usize::from(expected.is_ok()));
            assert!(session.anchor().is_none());
        }
    }

    #[test]
    fn blinks_across_dispatch_do_not_reset_the_ineffective_action_count() {
        let mut session = VisualSession::new(Scope::Window, 7, "one".into());
        session.set_opt_in(true);
        let mut pixels = vec![0; 256 * 160 * 4];
        for i in 0..=3 {
            let mut next = anchor();
            next.frame_sha256 = format!("{i:064x}");
            pixels[..4].fill(if i % 2 == 0 { 0 } else { 255 });
            let frame = LumaFrame::surface(&next, 256, 160, &pixels).unwrap();
            let result = session.bind(next, Some(frame));
            if i == 3 {
                assert_eq!(result, Err(NotCalm));
                assert!(!session.is_opted_in());
                break;
            }
            result.unwrap();
            let digest = session.state_hash().unwrap().to_owned();
            session.invalidate_frame();
            session.delivered(super::super::plan::VisualAction::Click { at: NormPoint { u: 0.5, v: 0.5 } }, &digest);
        }
    }

    #[test]
    fn unchanged_captures_after_three_deliveries_revoke_opt_in() {
        let mut session = ready();
        let mut clicks = 0;
        for i in 1..=3 {
            let token = request(&mut session);
            session.approve_pending(token, now_ms()).unwrap();
            let mut executor = VisualExecutor::new(Driver(&mut clicks, false));
            session.dispatch_approved(&mut executor, &live(), now_ms()).unwrap();
            let next = session.set_verified_anchor(anchor());
            assert_eq!(next, if i == 3 { Err(NotCalm) } else { Ok(()) });
        }
        assert!(!session.is_opted_in());
        assert_eq!(clicks, 3);
    }

    #[test]
    fn rejection_expiry_and_replaced_frames_invalidate_tokens() {
        let mut session = ready();
        let old = request(&mut session);
        session.reject_pending(old).unwrap();
        let token = request(&mut session);
        assert_eq!(session.approve_pending(old, now_ms()), Err(ReviewMismatch));
        let deadline = session.review(now_ms()).unwrap().deadline_ms();
        assert_eq!(session.approve_pending(token, deadline), Err(ReviewExpired));
        assert!(session.review(deadline).is_none());
        let token = request(&mut session);
        session.set_verified_anchor(SurfaceAnchor { frame_sha256: "cd".repeat(32), ..anchor() }).unwrap();
        assert_eq!(session.approve_pending(token, now_ms()), Err(ReviewClosed));
        assert_eq!(session.set_verified_anchor(SurfaceAnchor { window_id: 8, ..anchor() }), Err(WindowMismatch));
        assert!(session.anchor().is_none());
        assert_eq!(session.set_verified_anchor(SurfaceAnchor { generation: "two".into(), ..anchor() }), Err(GenerationMismatch));
    }

    #[test]
    fn approval_expires_before_dispatch_and_cannot_be_replayed() {
        let mut session = ready();
        let token = request(&mut session);
        let deadline = session.review(now_ms()).unwrap().deadline_ms();
        session.approve_pending(token, deadline - 1).unwrap();
        let mut clicks = 0;
        let mut executor = VisualExecutor::new(Driver(&mut clicks, false));
        assert_eq!(session.dispatch_approved(&mut executor, &live(), deadline), Err(ReviewExpired));
        assert_eq!(session.dispatch_approved(&mut executor, &live(), deadline), Err(ReviewClosed));
        assert_eq!(clicks, 0);
    }

    #[test]
    fn new_target_movement_and_revocation_remove_previous_highlights() {
        let mut session = ready();
        let mark = || AnnotationShape::Circle { center: NormPoint { u: 0.3, v: 0.4 }, radius_px: 10.0 };
        session.annotate(Some(mark())).unwrap();
        let token = request(&mut session);
        assert!(session.annotations().shapes().is_empty());
        let mut moved = anchor();
        moved.bounds.x += 20.0;
        session.set_verified_anchor(moved).unwrap();
        assert_eq!(session.approve_pending(token, now_ms()), Err(ReviewClosed));
        session.annotate(Some(mark())).unwrap();
        session.on_pause_or_stop();
        assert!(session.annotations().shapes().is_empty());
        assert_eq!(session.annotate(Some(mark())), Err(OptInRequired));
    }

    #[test]
    fn interruptions_clear_even_approved_work_and_require_fresh_consent() {
        let stops: [fn(&mut VisualSession); 4] = [
            VisualSession::on_takeover, VisualSession::on_pause_or_stop, VisualSession::on_thread_switch,
            |session| session.set_opt_in(false),
        ];
        for stop in stops {
            let mut session = ready();
            let token = request(&mut session);
            session.approve_pending(token, now_ms()).unwrap();
            session.annotate(Some(AnnotationShape::Label { at: NormPoint { u: 0.1, v: 0.2 }, text: "A".into() })).unwrap();
            stop(&mut session);
            assert!(!session.is_opted_in());
            assert!(session.annotations().shapes().is_empty());
            assert!(session.anchor().is_none());
            assert_eq!(session.approve_pending(token, now_ms()), Err(ReviewClosed));
        }
    }
}
