use super::plan::*;
use super::review::{Token, VisualReview, now_ms};

type Outcome = Result<(), SurfaceError>;

/// Keep the balancing events with the backend that created them. Cleanup continues
/// through failed releases and retries only outstanding ups when the guard drops.
pub(super) struct Held<T> {
    pub(super) ups: Vec<T>,
    release: fn(&T) -> Outcome,
}

impl<T> Held<T> {
    pub(super) fn new(release: fn(&T) -> Outcome) -> Self {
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
pub(crate) trait SurfaceDriver {
    fn observe(&mut self) -> Result<LiveSurface, SurfaceError>;
    fn type_text(&mut self, _: &str) -> Outcome { Err(SurfaceError::DriverUnavailable) }
    fn press_key(&mut self, _: &str, _: &[String]) -> Outcome { Err(SurfaceError::DriverUnavailable) }
    fn takeover(&mut self) -> bool;
    fn click(&mut self, at: Point) -> Outcome;
    fn double_click(&mut self, at: Point) -> Outcome;
    fn drag(&mut self, from: Point, to: Point) -> Outcome;
    fn scroll(&mut self, at: Point, delta_y: i32) -> Outcome;
}

pub(crate) struct NoopDriver;

impl SurfaceDriver for NoopDriver {
    fn observe(&mut self) -> Result<LiveSurface, SurfaceError> { Err(SurfaceError::DriverUnavailable) }
    fn takeover(&mut self) -> bool { true }
    fn click(&mut self, _: Point) -> Outcome { Err(SurfaceError::DriverUnavailable) }
    fn double_click(&mut self, _: Point) -> Outcome { Err(SurfaceError::DriverUnavailable) }
    fn drag(&mut self, _: Point, _: Point) -> Outcome { Err(SurfaceError::DriverUnavailable) }
    fn scroll(&mut self, _: Point, _: i32) -> Outcome { Err(SurfaceError::DriverUnavailable) }
}

pub(crate) struct VisualExecutor<D: SurfaceDriver> {
    driver: D,
}

impl<D: SurfaceDriver> VisualExecutor<D> {
    pub fn new(driver: D) -> Self { Self { driver } }

    /// An error after dispatch can mean partial delivery. Pause on takeover and never retry.
    pub fn execute(&mut self, review: &mut VisualReview, token: Token, anchor: &SurfaceAnchor, action: VisualAction) -> Outcome {
        review.consume_approved(token, anchor, &action, now_ms())?;
        let live = self.driver.observe()?;
        validate_anchor(anchor, &live)?;
        let (at, end) = action.points(anchor)?;
        if review.is_expired(now_ms()) { return Err(SurfaceError::ReviewExpired); }
        if self.driver.takeover() { return Err(SurfaceError::TakeoverDetected); }
        let result = match action {
            VisualAction::TypeText { text } => self.driver.type_text(&text),
            VisualAction::Key { key, modifiers } => self.driver.press_key(&key, &modifiers),
            VisualAction::Click { .. } => self.driver.click(at),
            VisualAction::DoubleClick { .. } => self.driver.double_click(at),
            VisualAction::Drag { .. } => self.driver.drag(at, end.ok_or(SurfaceError::InvalidPoint)?),
            VisualAction::Scroll { delta_y, .. } => self.driver.scroll(at, delta_y),
        };
        if self.driver.takeover() { return Err(SurfaceError::TakeoverAfterDispatch); }
        result
    }
}

/// Quartz shares the capture's top-left desktop point space, including on Retina displays.
#[cfg(target_os = "macos")]
pub(crate) fn quartz_point(anchor: &SurfaceAnchor, at: NormPoint) -> Result<Point, SurfaceError> {
    resolve_point(anchor, at)
}

/// Scale only window-local offsets. The host supplies the physical origin on the virtual desktop.
#[cfg(windows)]
pub(crate) fn windows_pixel(anchor: &SurfaceAnchor, at: NormPoint, origin: (i32, i32)) -> Result<(i32, i32), SurfaceError> {
    let (x, y) = resolve_point(anchor, at)?;
    let pixel = |start: i32, offset: f64| {
        let n = (f64::from(start) + offset * anchor.scale_factor).round();
        if !(f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(&n) { return Err(SurfaceError::InvalidPoint); }
        Ok(n as i32)
    };
    Ok((pixel(origin.0, x - anchor.bounds.x)?, pixel(origin.1, y - anchor.bounds.y)?))
}
