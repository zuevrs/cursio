//! Quartz delivery for a reviewed window. Run on a worker while the listen-only tap stays live.
use super::plan::{Point, SurfaceError};

/// Omit the starting point and land exactly on the target. An empty path refuses motion.
pub(crate) fn eased_steps(from: Point, to: Point, steps: usize) -> Vec<Point> {
    if ![from.0, from.1, to.0, to.1].into_iter().all(f64::is_finite) { return Vec::new(); }
    let count = steps.clamp(2, 16);
    let mut path = Vec::with_capacity(count);
    for i in 1..count {
        let t = i as f64 / count as f64;
        let weight = t * t * (3.0 - 2.0 * t);
        let mix = |a: f64, b: f64| a * (1.0 - weight) + b * weight;
        let point = (mix(from.0, to.0), mix(from.1, to.1));
        if !point.0.is_finite() || !point.1.is_finite() { return Vec::new(); }
        path.push(point);
    }
    path.push(to);
    path
}

fn permission(secure: bool, allowed: bool, takeover: bool, release: bool) -> Result<(), SurfaceError> {
    if secure { return Err(SurfaceError::PasswordFieldActive); }
    if !allowed { return Err(SurfaceError::DriverUnavailable); }
    if takeover && !release { return Err(SurfaceError::TakeoverDetected); }
    Ok(())
}

#[cfg(target_os = "macos")]
#[allow(unused_imports)]
pub(crate) use native::{display, MacSurfaceDriver, SurfaceFacts, sample_live_surface};

#[cfg(target_os = "macos")]
mod native {
    use super::{eased_steps, permission};
    use crate::screen::{self, Program, attended_mac};
    use crate::screen::attended_visual::{delivery::SurfaceDriver, plan::*};
    use core_graphics::display::CGDisplay;
    use core_graphics::event::{CGEvent, CGEventTapLocation, CGEventType, CGMouseButton, EventField, ScrollEventUnit};
    use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
    use core_graphics::geometry::CGPoint;
    use std::{thread, time::Duration};

    type Outcome = Result<(), SurfaceError>;

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGPreflightPostEventAccess() -> bool;
    }
    #[link(name = "Carbon", kind = "framework")]
    unsafe extern "C" {
        fn IsSecureEventInputEnabled() -> u8;
    }

    fn secure() -> bool {
        // SAFETY: Carbon returns a Boolean byte and takes no arguments.
        unsafe { IsSecureEventInputEnabled() != 0 }
    }

    fn taken() -> bool { attended_mac::state() != attended_mac::State::Running }

    fn check(release: bool) -> Outcome {
        // SAFETY: This no-argument query checks permission without requesting it.
        permission(secure(), unsafe { CGPreflightPostEventAccess() }, taken(), release)
    }

    /// The host reads these from the current lease and capture, independently of the review.
    pub(crate) struct SurfaceFacts {
        pub generation: String,
        pub frame_sha256: String,
        pub visual_opt_in: bool,
        pub has_password_field: bool,
        pub calm_ms: u64,
    }

    /// Choose the display containing the largest visible area in desktop points.
    pub(crate) fn display(rect: SurfaceRect) -> Option<(u32, f64)> {
        let mut best = None;
        let mut largest = 0.0;
        for id in CGDisplay::active_displays().ok()? {
            let display = CGDisplay::new(id);
            let b = display.bounds();
            let width = rect.right().min(b.origin.x + b.size.width) - rect.x.max(b.origin.x);
            let height = rect.bottom().min(b.origin.y + b.size.height) - rect.y.max(b.origin.y);
            if width > 0.0 && height > 0.0 && width * height > largest {
                largest = width * height;
                best = Some(display);
            }
        }
        let display = best?;
        let mode = display.display_mode()?;
        Some((display.id, mode.pixel_width() as f64 / mode.width() as f64))
    }

    pub(crate) fn sample_live_surface(id: u32, owner: Program, facts: SurfaceFacts) -> LiveSurface {
        let mut live = LiveSurface {
            current: None, is_cursio_window: false, secure_input: secure(), takeover: taken(),
            has_password_field: facts.has_password_field, visual_opt_in: facts.visual_opt_in,
            foreground: false, calm_ms: facts.calm_ms,
        };
        let Ok(windows) = screen::windows_on_screen() else { return live };
        let Some(w) = windows.iter().find(|w| w.id == id) else { return live };
        live.is_cursio_window = w.is_cursios();
        if !w.is_app_window() || w.pid != owner.pid || owner.started.is_none()
            || attended_mac::process_started(w.pid) != owner.started {
            return live;
        }
        let bounds = SurfaceRect { x: w.x, y: w.y, width: w.width, height: w.height };
        let Some((display_id, scale_factor)) = display(bounds) else { return live };
        live.foreground = windows.iter().find(|w| w.is_app_window()).is_some_and(|w| w.id == id)
            && screen::app_in_front().is_some_and(|front| front.pid == Some(w.pid) && !front.is_cursio());
        live.current = Some(SurfaceAnchor {
            window_id: id, generation: facts.generation, frame_sha256: facts.frame_sha256,
            display_id, scale_factor, bounds,
        });
        live
    }

    pub(crate) struct MacSurfaceDriver<'a> {
        anchor: &'a SurfaceAnchor,
        owner: Program,
        facts: &'a dyn Fn() -> Result<SurfaceFacts, SurfaceError>,
    }

    fn mouse(source: &CGEventSource, kind: CGEventType, at: Point, count: i64) -> Result<CGEvent, SurfaceError> {
        let event = CGEvent::new_mouse_event(source.clone(), kind, CGPoint::new(at.0, at.1), CGMouseButton::Left)
            .map_err(|()| SurfaceError::DriverUnavailable)?;
        event.set_integer_value_field(EventField::MOUSE_EVENT_CLICK_STATE, count);
        Ok(event)
    }

    /// Only a balancing up may pass a takeover. Secure input and denied access block even cleanup.
    fn post(event: &CGEvent, release: bool) -> Outcome {
        event.set_integer_value_field(EventField::EVENT_SOURCE_USER_DATA, attended_mac::OWN_INPUT_MARK);
        check(release)?;
        event.post(CGEventTapLocation::HID);
        Ok(())
    }

    fn path(from: Point, to: Point) -> Result<Vec<Point>, SurfaceError> {
        let steps = ((to.0 - from.0).hypot(to.1 - from.1) / 30.0).ceil() as usize;
        let points = eased_steps(from, to, steps);
        if points.is_empty() { return Err(SurfaceError::InvalidPoint); }
        Ok(points)
    }

    impl<'a> MacSurfaceDriver<'a> {
        pub(crate) fn new(anchor: &'a SurfaceAnchor, owner: Program, facts: &'a dyn Fn() -> Result<SurfaceFacts, SurfaceError>) -> Self {
            Self { anchor, owner, facts }
        }

        fn hit(&self, point: Point) -> Outcome {
            let windows = screen::windows_on_screen().map_err(|_| SurfaceError::DriverUnavailable)?;
            let w = screen::at(&windows, point.0, point.1).ok_or(SurfaceError::NotForeground)?;
            if w.is_cursios() { return Err(SurfaceError::CursioOwnWindow); }
            if w.id != self.anchor.window_id || w.pid != self.owner.pid { return Err(SurfaceError::NotForeground); }
            Ok(())
        }

        fn approach(&mut self, at: Point) -> Result<CGEventSource, SurfaceError> {
            check(false)?;
            self.hit(at)?;
            let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState).map_err(|()| SurfaceError::DriverUnavailable)?;
            let here = CGEvent::new(source.clone()).map_err(|()| SurfaceError::DriverUnavailable)?.location();
            for point in path((here.x, here.y), at)? {
                post(&mouse(&source, CGEventType::MouseMoved, point, 0)?, false)?;
                thread::sleep(Duration::from_millis(8));
            }
            let live = self.observe()?;
            validate_anchor(self.anchor, &live)?;
            self.hit(at)?;
            Ok(source)
        }

        fn press(&self, source: &CGEventSource, at: Point, count: i64, drag: &[Point]) -> Outcome {
            // Reserve the release before pressing so construction failure cannot strand a drag.
            let up = mouse(source, CGEventType::LeftMouseUp, at, count)?;
            post(&mouse(source, CGEventType::LeftMouseDown, at, count)?, false)?;
            let mut last = at;
            let motion = (|| {
                for &point in drag {
                    thread::sleep(Duration::from_millis(10));
                    check(false)?;
                    self.hit(point)?;
                    post(&mouse(source, CGEventType::LeftMouseDragged, point, count)?, false)?;
                    last = point;
                }
                check(false)
            })();
            let location = if taken() {
                CGEvent::new(source.clone()).ok().map(|event| event.location())
            } else { None };
            up.set_location(location.unwrap_or_else(|| CGPoint::new(last.0, last.1)));
            post(&up, true)?;
            motion
        }
    }

    impl SurfaceDriver for MacSurfaceDriver<'_> {
        fn observe(&mut self) -> Result<LiveSurface, SurfaceError> {
            Ok(sample_live_surface(self.anchor.window_id, self.owner, (self.facts)()?))
        }

        fn takeover(&mut self) -> bool { taken() }

        fn click(&mut self, at: Point) -> Outcome {
            let source = self.approach(at)?;
            self.press(&source, at, 1, &[])
        }

        fn double_click(&mut self, at: Point) -> Outcome {
            let source = self.approach(at)?;
            self.press(&source, at, 1, &[])?;
            thread::sleep(Duration::from_millis(40));
            self.hit(at)?;
            self.press(&source, at, 2, &[])
        }

        fn drag(&mut self, from: Point, to: Point) -> Outcome {
            let points = path(from, to)?;
            self.hit(to)?;
            let source = self.approach(from)?;
            self.press(&source, from, 1, &points)
        }

        fn scroll(&mut self, at: Point, delta_y: i32) -> Outcome {
            if delta_y == 0 { return Err(SurfaceError::InvalidScroll); }
            let source = self.approach(at)?;
            let wheel = CGEvent::new_scroll_event(source, ScrollEventUnit::LINE, 1, -delta_y.clamp(-200, 200), 0, 0)
                .map_err(|()| SurfaceError::DriverUnavailable)?;
            wheel.set_location(CGPoint::new(at.0, at.1));
            post(&wheel, false)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_accelerates_then_slows_and_lands_exactly() {
        let points = eased_steps((-8.0, 8.0), (8.0, -8.0), 4);
        assert_eq!(points, [(-5.5, 5.5), (0.0, 0.0), (5.5, -5.5), (8.0, -8.0)]);
    }

    #[test]
    fn motion_is_bounded_even_at_extreme_distances() {
        let at = (-4.0, 5.0);
        assert_eq!(eased_steps(at, at, 0), [at, at]);
        let points = eased_steps((f64::MIN, 0.0), (f64::MAX, 0.0), usize::MAX);
        assert_eq!(points.len(), 16);
        assert!(points.windows(2).all(|pair| pair[0].0 < pair[1].0));
    }

    #[test]
    fn invalid_coordinates_never_produce_partial_motion() {
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert!(eased_steps((bad, 0.0), (0.0, 0.0), 8).is_empty());
            assert!(eased_steps((0.0, 0.0), (0.0, bad), 8).is_empty());
        }
    }

    #[test]
    fn posting_requires_all_three_checks() {
        assert_eq!(permission(true, true, true, true), Err(SurfaceError::PasswordFieldActive));
        assert_eq!(permission(false, false, true, true), Err(SurfaceError::DriverUnavailable));
        assert_eq!(permission(false, true, true, false), Err(SurfaceError::TakeoverDetected));
        assert_eq!(permission(false, true, false, false), Ok(()));
        assert_eq!(permission(false, true, true, true), Ok(()));
    }
}
