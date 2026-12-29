use super::plan::*;
use super::frame_gate::ScreenDelta;
use super::guards::Deadline;
use super::review::{Token, VisualReview, now_ms};

// Wait steps can last three seconds. Leave time to check the window on both sides.
const STEP_MS: u64 = 5000;

pub fn remaining_ms() -> u64 { Deadline::remaining() }

impl SurfaceError {
    /// A timeout can follow partial input. Recovery never repeats the operation.
    pub fn recovery(self) -> &'static str {
        use SurfaceError::*;
        match self {
            DeadlineExceeded | DriverUnavailable => "wait_for_response_then_inspect",
            WindowGone => "restore_or_reselect_window",
            NotForeground => "bring_window_to_front_then_inspect",
            PasswordFieldActive => "pause_for_person",
            TakeoverDetected | TakeoverAfterDispatch => "wait_for_resume",
            _ => "request_fresh_frame_and_review",
        }
    }
}

#[derive(Debug)]
pub struct BatchResult {
    pub completed_steps: usize,
    pub outcome: Result<(), SurfaceError>,
    pub successor: Option<SurfaceAnchor>,
    pub screen_delta: Option<ScreenDelta>,
    pub recovery: Option<&'static str>,
}

type Capture<'a> = dyn FnMut() -> Result<LiveSurface, SurfaceError> + 'a;

type Outcome = Result<(), SurfaceError>;

/// Keep the balancing events with the backend that created them. Cleanup continues
/// through failed releases and retries only outstanding ups when the guard drops.
pub(in crate::screen) struct Held<T> {
    pub(in crate::screen) ups: Vec<T>,
    release: fn(&T) -> Outcome,
}

impl<T> Held<T> {
    pub(in crate::screen) fn new(release: fn(&T) -> Outcome) -> Self {
        Self { ups: Vec::with_capacity(5), release }
    }

    pub(super) fn finish(&mut self) -> Outcome {
        let mut result = Ok(());
        for i in (0..self.ups.len()).rev() {
            match (self.release)(&self.ups[i]) {
                Ok(()) => { self.ups.remove(i); }
                Err(error) => result = Err(error),
            }
        }
        result
    }
}

impl<T> Drop for Held<T> {
    fn drop(&mut self) {
        if self.finish().is_err() { let _ = self.finish(); }
    }
}

/// The host samples current lease and window facts on demand. An unavailable backend refuses delivery.
pub trait SurfaceDriver {
    fn observe(&mut self) -> Result<LiveSurface, SurfaceError>;
    fn type_text(&mut self, _: &str) -> Outcome { Err(SurfaceError::DriverUnavailable) }
    fn press_key(&mut self, _: &str, _: &[String]) -> Outcome { Err(SurfaceError::DriverUnavailable) }
    fn takeover(&mut self) -> bool;
    fn click(&mut self, at: Point) -> Outcome;
    fn double_click(&mut self, at: Point) -> Outcome;
    fn drag(&mut self, from: Point, to: Point) -> Outcome;
    fn scroll(&mut self, at: Point, delta_y: i32) -> Outcome;
    fn hover(&mut self, _: Point) -> Outcome { Err(SurfaceError::DriverUnavailable) }
}

/// Each sample is a move only. The backend checks the lease and window immediately before posting it.
pub(super) fn glide<T>(points: impl IntoIterator<Item = T>, mut move_to: impl FnMut(T) -> Outcome) -> Outcome {
    for point in points {
        if remaining_ms() == 0 { return Err(SurfaceError::DeadlineExceeded); }
        move_to(point)?;
        std::thread::sleep(std::time::Duration::from_millis(8.min(remaining_ms())));
    }
    Ok(())
}

pub struct NoopDriver;

impl SurfaceDriver for NoopDriver {
    fn observe(&mut self) -> Result<LiveSurface, SurfaceError> { Err(SurfaceError::DriverUnavailable) }
    fn takeover(&mut self) -> bool { true }
    fn click(&mut self, _: Point) -> Outcome { Err(SurfaceError::DriverUnavailable) }
    fn double_click(&mut self, _: Point) -> Outcome { Err(SurfaceError::DriverUnavailable) }
    fn drag(&mut self, _: Point, _: Point) -> Outcome { Err(SurfaceError::DriverUnavailable) }
    fn scroll(&mut self, _: Point, _: i32) -> Outcome { Err(SurfaceError::DriverUnavailable) }
}

pub struct VisualExecutor<D: SurfaceDriver> {
    driver: D,
}

impl<D: SurfaceDriver> VisualExecutor<D> {
    pub fn new(driver: D) -> Self { Self { driver } }

    /// An error after dispatch can mean partial delivery. Pause on takeover and never retry.
    pub fn execute(&mut self, review: &mut VisualReview, token: Token, anchor: &SurfaceAnchor, action: VisualAction) -> Outcome {
        if let VisualAction::Batch(batch) = action {
            return self.execute_batch(review, token, anchor, batch, None).outcome;
        }
        review.consume_approved(token, anchor, &action, now_ms())?;
        self.step(review, anchor, action)
    }

    /// The token covers the ordered, normalized steps and their time budget together.
    pub fn execute_batch(&mut self, review: &mut VisualReview, token: Token, anchor: &SurfaceAnchor,
                         batch: ActionBatch, capture: Option<&mut Capture<'_>>) -> BatchResult {
        self.execute_observed(review, token, anchor, VisualAction::Batch(batch), capture)
    }

    pub(in crate::screen) fn execute_observed(&mut self, review: &mut VisualReview, token: Token, anchor: &SurfaceAnchor,
                                             approved: VisualAction, capture: Option<&mut Capture<'_>>) -> BatchResult {
        let budget = match &approved {
            VisualAction::Batch(batch) => batch.deadline_ms,
            _ => STEP_MS,
        };
        let _budget = Deadline::enter(review.deadline_ms().min(now_ms().saturating_add(budget)));
        let mut completed_steps = 0;
        let mut successor = None;
        let mut screen_delta = None;
        let outcome = (|| {
            review.consume_approved(token, anchor, &approved, now_ms())?;
            let steps = match approved {
                VisualAction::Batch(batch) => batch.actions,
                action => vec![action],
            };
            let before = crate::screen::attended_agent::mcp::baseline(&anchor.frame_sha256);
            for action in steps {
                self.step(review, anchor, action)?;
                completed_steps += 1;
                check_time(review)?;
            }
            if let Some(capture) = capture {
                let takeover = self.driver.takeover();
                check_time(review)?;
                if takeover { return Err(SurfaceError::TakeoverAfterDispatch); }
                let captured = capture();
                check_time(review)?;
                let live = captured?;
                let takeover = self.driver.takeover();
                check_time(review)?;
                if takeover { return Err(SurfaceError::TakeoverAfterDispatch); }
                // A successor may have different pixels, never a different window or lease.
                let mut expected = anchor.clone();
                expected.frame_sha256 = live.current.as_ref().ok_or(SurfaceError::WindowGone)?.frame_sha256.clone();
                validate_anchor(&expected, &live)?;
                screen_delta = before.and_then(|frame| frame.delta(&expected.frame_sha256));
                successor = live.current;
            }
            Ok(())
        })();
        let recovery = outcome.err().map(SurfaceError::recovery);
        BatchResult { completed_steps, outcome, successor, screen_delta, recovery }
    }

    fn step(&mut self, review: &VisualReview, anchor: &SurfaceAnchor, action: VisualAction) -> Outcome {
        let _step = Deadline::enter(review.deadline_ms().min(now_ms().saturating_add(STEP_MS)));
        check_time(review)?;
        let live = self.driver.observe();
        check_time(review)?;
        validate_anchor(anchor, &live?)?;
        let (at, end) = action.points(anchor)?;
        check_time(review)?;
        let takeover = self.driver.takeover();
        check_time(review)?;
        if takeover { return Err(SurfaceError::TakeoverDetected); }
        let result = match action {
            VisualAction::Batch(_) => return Err(SurfaceError::InvalidBatch),
            VisualAction::Wait { ms } => {
                let until = now_ms() + u64::from(ms);
                loop {
                    check_time(review)?;
                    let takeover = self.driver.takeover();
                    check_time(review)?;
                    if takeover { return Err(SurfaceError::TakeoverDetected); }
                    let remaining = until.saturating_sub(now_ms());
                    if remaining == 0 { break; }
                    std::thread::sleep(std::time::Duration::from_millis(remaining.min(10).min(remaining_ms())));
                }
                Ok(())
            }
            VisualAction::TypeText { text } => self.driver.type_text(&text),
            VisualAction::Key { key, modifiers } => self.driver.press_key(&key, &modifiers),
            VisualAction::Hover { .. } => self.driver.hover(at),
            VisualAction::Click { .. } => self.driver.click(at),
            VisualAction::DoubleClick { .. } => self.driver.double_click(at),
            VisualAction::Drag { .. } => self.driver.drag(at, end.ok_or(SurfaceError::InvalidPoint)?),
            VisualAction::Scroll { delta_y, .. } => self.driver.scroll(at, delta_y),
        };
        let takeover = self.driver.takeover();
        check_time(review)?;
        if takeover { return Err(SurfaceError::TakeoverAfterDispatch); }
        result
    }
}

fn check_time(review: &VisualReview) -> Outcome {
    let now = now_ms();
    if review.is_expired(now) { return Err(SurfaceError::ReviewExpired); }
    if remaining_ms() == 0 { return Err(SurfaceError::DeadlineExceeded); }
    Ok(())
}

/// Quartz shares the capture's top-left desktop point space, including on Retina displays.
#[cfg(target_os = "macos")]
pub fn quartz_point(anchor: &SurfaceAnchor, at: NormPoint) -> Result<Point, SurfaceError> {
    resolve_point(anchor, at)
}

/// Scale only window-local offsets. The host supplies the physical origin on the virtual desktop.
#[cfg(windows)]
pub fn windows_pixel(anchor: &SurfaceAnchor, at: NormPoint, origin: (i32, i32)) -> Result<(i32, i32), SurfaceError> {
    let (x, y) = resolve_point(anchor, at)?;
    let pixel = |start: i32, offset: f64| {
        let n = (f64::from(start) + offset * anchor.scale_factor).round();
        if !(f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(&n) { return Err(SurfaceError::InvalidPoint); }
        Ok(n as i32)
    };
    Ok((pixel(origin.0, x - anchor.bounds.x)?, pixel(origin.1, y - anchor.bounds.y)?))
}

#[cfg(test)]
mod batch_tests {
    use super::*;
    use super::super::session::tests::anchor;
    use SurfaceError::*;

    fn live() -> LiveSurface {
        LiveSurface {
            current: Some(anchor()), is_cursio_window: false, secure_input: false, has_password_field: false,
            visual_opt_in: true, foreground: true, takeover: false, calm_ms: 300,
        }
    }

    #[derive(Default)]
    struct Driver {
        observations: usize,
        clicks: usize,
        interrupt: Option<SurfaceError>,
    }

    impl SurfaceDriver for Driver {
        fn observe(&mut self) -> Result<LiveSurface, SurfaceError> {
            self.observations += 1;
            let mut sample = live();
            if self.observations == 2 {
                match self.interrupt {
                    Some(TakeoverDetected) => sample.takeover = true,
                    Some(PasswordFieldActive) => sample.has_password_field = true,
                    Some(NotForeground) => sample.foreground = false,
                    Some(error) => return Err(error),
                    None => {}
                }
            }
            Ok(sample)
        }
        fn takeover(&mut self) -> bool { false }
        fn click(&mut self, _: Point) -> Outcome { self.clicks += 1; Ok(()) }
        fn double_click(&mut self, _: Point) -> Outcome { unreachable!() }
        fn drag(&mut self, _: Point, _: Point) -> Outcome { unreachable!() }
        fn scroll(&mut self, _: Point, _: i32) -> Outcome { unreachable!() }
    }

    fn clicks() -> ActionBatch {
        ActionBatch { actions: vec![VisualAction::Click { at: NormPoint { u: 0.5, v: 0.5 } }; 3], deadline_ms: 5000 }
    }

    fn approved(batch: &ActionBatch) -> VisualReview {
        let mut review = VisualReview::prepare(anchor(), VisualAction::Batch(batch.clone()), &batch.summary()).unwrap();
        review.approve(review.token(), now_ms()).unwrap();
        review
    }

    #[test]
    fn interrupted_hover_never_posts_the_remaining_moves() {
        for error in [TakeoverDetected, BoundsMoved] {
            let mut moves = Vec::new();
            let result = glide([1, 2, 3], |point| {
                if point == 2 { return Err(error); }
                moves.push(point);
                Ok(())
            });
            assert_eq!(result, Err(error));
            assert_eq!(moves, [1]);
        }
    }

    #[test]
    fn refusal_stops_before_the_second_click_and_spends_the_review() {
        for error in [TakeoverDetected, NotForeground, PasswordFieldActive, WindowGone, FrameStale] {
            let mut executor = VisualExecutor::new(Driver { interrupt: Some(error), ..Driver::default() });
            let mut review = approved(&clicks());
            let token = review.token();
            let result = executor.execute_batch(&mut review, token, &anchor(), clicks(), Some(&mut || panic!()));
            assert_eq!(result.outcome, Err(error));
            assert_eq!(result.recovery, Some(error.recovery()));
            assert!(result.screen_delta.is_none());
            assert_eq!((result.completed_steps, executor.driver.clicks, executor.driver.observations), (1, 1, 2));
            assert!(result.successor.is_none());
            assert_eq!(executor.execute_batch(&mut review, token, &anchor(), clicks(), None).outcome, Err(ReviewClosed));
        }
    }

    #[test]
    fn only_a_fresh_visual_observation_of_the_same_window_can_follow_delivery() {
        for id in [7, 8] {
            let mut executor = VisualExecutor::new(Driver::default());
            let mut review = approved(&clicks());
            let token = review.token();
            let next = SurfaceAnchor { window_id: id, frame_sha256: "cd".repeat(32), ..anchor() };
            let mut captures = 0;
            let result = executor.execute_batch(&mut review, token, &anchor(), clicks(), Some(&mut || {
                captures += 1;
                Ok(LiveSurface { current: Some(next.clone()), ..live() })
            }));
            assert_eq!((result.completed_steps, executor.driver.observations, captures), (3, 3, 1));
            if id == 7 {
                assert_eq!(result.outcome, Ok(()));
                assert_eq!(result.successor, Some(next));
            } else {
                assert_eq!(result.outcome, Err(WindowMismatch));
                assert!(result.successor.is_none());
            }
        }
    }

    #[test]
    fn single_actions_inherit_an_outer_deadline_and_spend_the_token() {
        let _expired = Deadline::enter(0);
        let mut executor = VisualExecutor::new(Driver::default());
        let action = clicks().actions.remove(0);
        let mut review = VisualReview::prepare(anchor(), action.clone(), "click").unwrap();
        let token = review.token();
        review.approve(token, now_ms()).unwrap();
        assert_eq!(executor.execute(&mut review, token, &anchor(), action.clone()), Err(DeadlineExceeded));
        assert_eq!(executor.execute(&mut review, token, &anchor(), action), Err(ReviewClosed));
        assert_eq!(executor.driver.observations, 0);
    }

    #[test]
    fn approval_binds_the_budget_and_a_wait_cannot_overrun_it_into_another_click() {
        let mut executor = VisualExecutor::new(Driver::default());
        let mut batch = clicks();
        batch.actions[1] = VisualAction::Wait { ms: 3000 };
        let mut review = approved(&batch);
        let token = review.token();
        batch.deadline_ms = 100;
        let result = executor.execute_batch(&mut review, token, &anchor(), batch.clone(), None);
        assert_eq!((result.outcome, result.completed_steps), (Err(ReviewMismatch), 0));
        let mut review = approved(&batch);
        let token = review.token();
        let result = executor.execute_batch(&mut review, token, &anchor(), batch, None);
        assert_eq!((result.outcome, result.completed_steps, executor.driver.clicks), (Err(DeadlineExceeded), 1, 1));
    }
}
