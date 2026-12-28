use super::canvas::{AnnotationScene, AnnotationShape::*};
use super::delivery::*;
use super::plan::{SurfaceError::*, VisualAction::*, *};
use super::review::*;
use crate::screen::{attended_agent::visual::parse, attended_ui::visual::badge};
use serde_json::json;

const MID: NormPoint = NormPoint { u: 0.5, v: 0.5 };
const CORNER: NormPoint = NormPoint { u: 1.0, v: 0.0 };
const CLICK: VisualAction = Click { at: MID };

fn anchor() -> SurfaceAnchor {
    SurfaceAnchor {
        window_id: 7, generation: "one".into(), frame_sha256: "ab".repeat(32), display_id: 3, scale_factor: 2.0,
        bounds: SurfaceRect { x: -300.0, y: 20.0, width: 200.0, height: 100.0 },
    }
}

fn live() -> LiveSurface {
    LiveSurface {
        current: Some(anchor()), is_cursio_window: false, secure_input: false, has_password_field: false,
        visual_opt_in: true, foreground: true, takeover: false, calm_ms: 300,
    }
}

#[test]
fn desktop_points_are_independent_of_pixel_density() {
    let a = anchor();
    assert_eq!(resolve_point(&a, MID), Ok((-200.0, 70.0)));
    assert_eq!(resolve_point(&a, CORNER), Ok((-100.0, 20.0)));
    for bad in [f64::NAN, f64::INFINITY, -0.01, 1.01] {
        assert_eq!(resolve_point(&a, NormPoint { u: bad, ..MID }), Err(InvalidPoint));
        assert_eq!(resolve_point(&a, NormPoint { v: bad, ..MID }), Err(InvalidPoint));
    }
    for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        let mut b = anchor();
        b.bounds.width = bad;
        assert_eq!(resolve_point(&b, MID), Err(InvalidBounds));
        b = anchor();
        b.scale_factor = bad;
        assert_eq!(resolve_point(&b, MID), Err(InvalidScale));
    }
}

#[test]
fn every_live_guard_must_hold() {
    let check = |l: LiveSurface| validate_anchor(&anchor(), &l);
    assert_eq!(check(live()), Ok(()));
    assert_eq!(check(LiveSurface { is_cursio_window: true, ..live() }), Err(CursioOwnWindow));
    assert_eq!(check(LiveSurface { has_password_field: true, ..live() }), Err(PasswordFieldActive));
    assert_eq!(check(LiveSurface { secure_input: true, ..live() }), Err(PasswordFieldActive));
    assert_eq!(check(LiveSurface { visual_opt_in: false, ..live() }), Err(OptInRequired));
    assert_eq!(check(LiveSurface { current: None, ..live() }), Err(WindowGone));
    assert_eq!(check(LiveSurface { foreground: false, ..live() }), Err(NotForeground));
    assert_eq!(check(LiveSurface { takeover: true, ..live() }), Err(TakeoverDetected));
    assert_eq!(check(LiveSurface { calm_ms: 299, ..live() }), Err(NotCalm));
    let changed = |a| check(LiveSurface { current: Some(a), ..live() });
    assert_eq!(changed(SurfaceAnchor { window_id: 8, ..anchor() }), Err(WindowMismatch));
    assert_eq!(changed(SurfaceAnchor { generation: "two".into(), ..anchor() }), Err(GenerationMismatch));
    assert_eq!(changed(SurfaceAnchor { frame_sha256: "ff".repeat(32), ..anchor() }), Err(FrameStale));
    assert_eq!(changed(SurfaceAnchor { display_id: 4, ..anchor() }), Err(DisplayChanged));
    assert_eq!(changed(SurfaceAnchor { scale_factor: 1.0, ..anchor() }), Err(ScaleChanged));
    let mut moved = anchor();
    moved.bounds.y += 0.5;
    assert_eq!(changed(moved.clone()), Ok(()));
    moved.bounds.y += 0.01;
    assert_eq!(changed(moved), Err(BoundsMoved));
}

fn review(action: VisualAction) -> VisualReview {
    VisualReview::prepare(anchor(), action, "target").expect("valid plan")
}

#[test]
fn crosshair_and_crop_cover_the_reviewed_drag_only_while_pending() {
    let mut r = review(Drag { from: MID, to: CORNER });
    let b = badge(&r, now_ms()).expect("pending");
    assert_eq!(b.crosshair, (-200.0, 70.0));
    assert_eq!(b.end, Some((-100.0, 20.0)));
    assert_eq!(b.crop.right(), anchor().bounds.right());
    assert_eq!(b.crop.y, anchor().bounds.y);
    let token = b.token;
    assert_eq!(r.approve(review(CLICK).token(), now_ms()), Err(ReviewMismatch));
    r.reject(token).expect("reject pending");
    assert!(badge(&r, now_ms()).is_none());
    assert_eq!(r.approve(token, now_ms()), Err(ReviewClosed));
}

#[test]
fn approval_expires_and_cannot_be_transferred_or_reused() {
    let mut r = review(CLICK);
    assert_eq!(r.approve(r.token(), r.deadline_ms()), Err(ReviewExpired));
    for (a, action, expired, error) in [
        (anchor(), CLICK, true, ReviewExpired),
        (anchor(), DoubleClick { at: MID }, false, ReviewMismatch),
        (SurfaceAnchor { window_id: 8, ..anchor() }, CLICK, false, ReviewMismatch),
    ] {
        let mut r = review(CLICK);
        let token = r.token();
        r.approve(token, now_ms()).expect("approve");
        let time = if expired { r.deadline_ms() } else { now_ms() };
        assert_eq!(r.consume_approved(token, &a, action, time), Err(error));
        assert_eq!(r.consume_approved(token, &anchor(), CLICK, time), Err(ReviewClosed));
    }
}

struct Driver<'a> {
    calls: &'a mut Vec<(Point, Option<Point>, i32)>,
    before: bool,
    after: bool,
}

type Outcome = Result<(), SurfaceError>;

impl SurfaceDriver for Driver<'_> {
    fn observe(&mut self) -> Result<LiveSurface, SurfaceError> {
        Ok(LiveSurface { takeover: self.before, ..live() })
    }
    fn takeover(&mut self) -> bool { self.after && !self.calls.is_empty() }
    fn click(&mut self, at: Point) -> Outcome { self.calls.push((at, None, 1)); Ok(()) }
    fn double_click(&mut self, at: Point) -> Outcome { self.calls.push((at, None, 2)); Ok(()) }
    fn drag(&mut self, from: Point, to: Point) -> Outcome { self.calls.push((from, Some(to), 0)); Ok(()) }
    fn scroll(&mut self, at: Point, delta: i32) -> Outcome { self.calls.push((at, None, delta)); Ok(()) }
}

#[test]
fn delivery_spends_approval_even_when_the_person_intervenes() {
    for (before, after, result) in [
        (true, false, Err(TakeoverDetected)), (false, true, Err(TakeoverAfterDispatch)), (false, false, Ok(())),
    ] {
        let mut calls = Vec::new();
        let mut executor = VisualExecutor::new(Driver { calls: &mut calls, before, after });
        let mut r = review(CLICK);
        let token = r.token();
        assert_eq!(executor.execute(&mut r, token, &anchor(), CLICK), Err(ApprovalRequired));
        r.approve(token, now_ms()).expect("approve");
        assert_eq!(executor.execute(&mut r, token, &anchor(), CLICK), result);
        assert_eq!(executor.execute(&mut r, token, &anchor(), CLICK), Err(ReviewClosed));
        assert_eq!(calls.len(), usize::from(!before));
    }
}

#[test]
fn dispatch_uses_the_reviewed_points_and_scroll_limit() {
    let mut calls = Vec::new();
    let mut executor = VisualExecutor::new(Driver { calls: &mut calls, before: false, after: false });
    for action in [DoubleClick { at: MID }, Drag { from: MID, to: CORNER }, Scroll { at: MID, delta_y: -500 }] {
        let mut r = review(action);
        let token = r.token();
        r.approve(token, now_ms()).expect("approve");
        let approved = r.action();
        executor.execute(&mut r, token, &anchor(), approved).expect("dispatch");
    }
    let p = (-200.0, 70.0);
    assert_eq!(calls, [(p, None, 2), (p, Some((-100.0, 20.0)), 0), (p, None, -200)]);
    assert_eq!(Scroll { at: MID, delta_y: 0 }.checked(), Err(InvalidScroll));
}

#[test]
fn shifted_frames_preserve_desktop_positions_and_failed_appends_are_atomic() {
    let mut scene = AnnotationScene::default();
    let a = anchor().bounds;
    let b = SurfaceRect { x: -100.0, ..a };
    let circle = Circle { center: MID, radius_px: 4.0 };
    scene.append_annotations(a, vec![circle.clone()]).expect("first");
    scene.append_annotations(b, vec![Label { at: MID, text: "z".repeat(121) }]).expect("second");
    assert_eq!(scene.bounds(), Some(SurfaceRect { width: 400.0, ..a }));
    assert_eq!(scene.shapes(), &[
        Circle { center: NormPoint { u: 0.25, ..MID }, radius_px: 4.0 },
        Label { at: NormPoint { u: 0.75, ..MID }, text: "z".repeat(120) },
    ]);
    let previous = scene.shapes().to_vec();
    let bad = Arrow { from: MID, to: NormPoint { v: -1.0, ..MID } };
    assert_eq!(scene.append_annotations(SurfaceRect { y: -100.0, ..a }, vec![bad]), Err(InvalidPoint));
    assert_eq!(scene.shapes(), previous);
    scene.append_annotations(a, vec![circle.clone(); 30]).expect("at capacity");
    assert_eq!(scene.append_annotations(a, vec![circle]), Err(TooManyShapes));
    scene.clear();
    assert!(scene.shapes().is_empty() && scene.bounds().is_none());
}

#[test]
fn agent_can_propose_only_normalized_actions_on_the_named_frame() {
    let request = json!({"frame_sha256": anchor().frame_sha256, "action": {"kind":"click","at":{"u":0.5,"v":0.5}}});
    let proposal = parse(&request.to_string()).expect("valid");
    assert_eq!(proposal.prepare(anchor(), "target").expect("fresh").action(), CLICK);
    let proposal = parse(&request.to_string()).expect("valid");
    assert!(matches!(proposal.prepare(SurfaceAnchor { frame_sha256: "00".repeat(32), ..anchor() }, ""), Err(FrameStale)));
    for path in ["", "/action", "/action/at"] {
        for key in ["x", "y", "coordinates"] {
            let mut bad = request.clone();
            bad.pointer_mut(path).expect("object")[key] = json!(1);
            assert!(parse(&bad.to_string()).is_err());
        }
    }
    for path in ["/action/at/u", "/action/at/v", "/frame_sha256", "/action"] {
        let mut bad = request.clone();
        *bad.pointer_mut(path).expect("field") = json!(1.1);
        assert!(parse(&bad.to_string()).is_err());
    }
}
