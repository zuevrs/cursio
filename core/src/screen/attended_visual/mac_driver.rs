//! Quartz delivery for a reviewed window. Run on a worker while the listen-only tap stays live.
use super::plan::{Point, SurfaceError};

/// Omit the starting point and land exactly on the target. An empty path refuses motion.
pub fn eased_steps(from: Point, to: Point, steps: usize) -> Vec<Point> {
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

fn approach_samples(points: Vec<Point>, mut ready: impl FnMut() -> Result<(), SurfaceError>,
    mut send: impl FnMut(Point) -> Result<(), SurfaceError>) -> Result<(), SurfaceError>
{
    super::delivery::glide(points, |point| {
        ready()?;
        send(point)
    })
}

fn type_scalars(text: &str, mut ready: impl FnMut() -> Result<(), SurfaceError>,
    mut send: impl FnMut(char) -> Result<(), SurfaceError>) -> Result<(), SurfaceError>
{
    for (index, c) in text.chars().enumerate() {
        ready().map_err(|error| if index == 0 { error } else { SurfaceError::DispatchUncertain })?;
        send(c).map_err(|_| SurfaceError::DispatchUncertain)?;
    }
    Ok(())
}

fn permission(secure: bool, allowed: bool, takeover: bool, release: bool) -> Result<(), SurfaceError> {
    if secure && !release { return Err(SurfaceError::PasswordFieldActive); }
    if !allowed && !release { return Err(SurfaceError::DriverUnavailable); }
    if takeover && !release { return Err(SurfaceError::TakeoverDetected); }
    Ok(())
}

#[cfg(target_os = "macos")]
#[allow(unused_imports)]
pub use native::{display, MacSurfaceDriver, SurfaceFacts, sample_live_surface};

#[cfg(target_os = "macos")]
mod native {
    use super::{eased_steps, permission};
    use crate::screen::{self, Program, attended_mac};
    use crate::screen::attended_visual::{delivery::{Held, SurfaceDriver, glide, remaining_ms}, frame_gate::FrameGate, plan::*};
    use core_graphics::display::CGDisplay;
    use core_graphics::event::{CGEvent, CGEventFlags as Flags, CGEventTapLocation, CGEventType, CGMouseButton, EventField, ScrollEventUnit};
    use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
    use core_graphics::geometry::CGPoint;
    use std::{thread, time::Duration};

    type Outcome = Result<(), SurfaceError>;

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGPreflightPostEventAccess() -> bool;
        fn CGEventSourceFlagsState(state: i32) -> u64;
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
    pub struct SurfaceFacts {
        pub generation: String,
        pub frame_sha256: String,
        pub visual_opt_in: bool,
        pub has_password_field: bool,
        pub calm_ms: u64,
    }

    /// Choose the display containing the largest visible area in desktop points.
    pub fn display(rect: SurfaceRect) -> Option<(u32, f64)> {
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

    pub fn sample_live_surface(id: u32, owner: Program, facts: SurfaceFacts) -> LiveSurface {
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

    pub struct MacSurfaceDriver<'a> {
        anchor: SurfaceAnchor,
        owner: Program,
        facts: &'a dyn Fn(bool) -> Result<SurfaceFacts, SurfaceError>,
        interrupted: &'a dyn Fn() -> bool,
    }

    mod access {
        use super::*;
        use core_foundation::{base::{CFType, CFTypeRef, TCFType}, boolean::CFBoolean,
            number::CFNumber, string::{CFString, CFStringRef}};
        use crate::screen::attended_visual::delivery::Press;
        use SurfaceError::*;

        #[link(name = "ApplicationServices", kind = "framework")]
        unsafe extern "C" {
            fn AXUIElementCreateApplication(pid: i32) -> CFTypeRef;
            fn AXUIElementCopyAttributeValue(node: CFTypeRef, key: CFStringRef, out: *mut CFTypeRef) -> i32;
            fn AXUIElementCopyElementAtPosition(app: CFTypeRef, x: f32, y: f32, out: *mut CFTypeRef) -> i32;
            fn AXUIElementGetPid(node: CFTypeRef, pid: *mut i32) -> i32;
            fn AXUIElementSetMessagingTimeout(node: CFTypeRef, seconds: f32) -> i32;
            fn AXUIElementPerformAction(node: CFTypeRef, action: CFStringRef) -> i32;
            fn AXUIElementSetAttributeValue(node: CFTypeRef, attr: CFStringRef, value: CFTypeRef) -> i32;
            fn AXValueGetTypeID() -> core_foundation::base::CFTypeID;
            fn AXValueGetValue(value: CFTypeRef, kind: u32, out: *mut std::ffi::c_void) -> bool;
        }

        fn attr(node: &CFType, key: &'static str) -> Result<Option<CFType>, SurfaceError> {
            let mut out = std::ptr::null();
            let key = CFString::from_static_string(key);
            // SAFETY: AX owns the source and transfers a successful copy to us.
            unsafe {
                match AXUIElementCopyAttributeValue(node.as_CFTypeRef(), key.as_concrete_TypeRef(), &mut out) {
                    0 if !out.is_null() => Ok(Some(CFType::wrap_under_create_rule(out))),
                    -25205 | -25212 => Ok(None),
                    _ => Err(DriverUnavailable),
                }
            }
        }

        fn string(node: &CFType, key: &'static str) -> Result<String, SurfaceError> {
            attr(node, key)?.and_then(|v| v.downcast::<CFString>()).map(|s| s.to_string()).ok_or(DriverUnavailable)
        }

        fn resolve(driver: &MacSurfaceDriver<'_>, point: Option<Point>) -> Result<(CFType, String), SurfaceError> {
            driver.keyboard_focus(Flags::empty())?;
            let mut pid = 0;
            // SAFETY: app and hit are owned AX references. All calls and
            // comparisons finish on the worker that obtained them.
            let (app, hit) = unsafe {
                let ptr = AXUIElementCreateApplication(driver.owner.pid);
                if ptr.is_null() { return Err(DriverUnavailable) }
                let app = CFType::wrap_under_create_rule(ptr);
                AXUIElementSetMessagingTimeout(ptr, 0.25);
                let hit = if let Some((x, y)) = point {
                    let mut out = std::ptr::null();
                    if AXUIElementCopyElementAtPosition(ptr, x as f32, y as f32, &mut out) != 0 || out.is_null() {
                        return Err(ViewChanged);
                    }
                    CFType::wrap_under_create_rule(out)
                } else { attr(&app, "AXFocusedUIElement")?.ok_or(InvalidKeyboard)? };
                if AXUIElementGetPid(hit.as_CFTypeRef(), &mut pid) != 0 || pid != driver.owner.pid { return Err(WindowMismatch) }
                AXUIElementSetMessagingTimeout(hit.as_CFTypeRef(), 0.25);
                (app, hit)
            };
            let window = attr(&app, "AXFocusedWindow")?.ok_or(NotForeground)?;
            if hit != window && attr(&hit, "AXWindow")?.as_ref() != Some(&window) { return Err(WindowMismatch) }
            if let Some(number) = attr(&window, "AXWindowNumber")?
                && number.downcast::<CFNumber>().and_then(|n| n.to_i64()) != Some(driver.anchor.window_id.into()) {
                return Err(WindowMismatch);
            }
            let role = string(&hit, "AXRole")?;
            if crate::screen::attended_agent::scoped::is_secure_role(&role)
                || attr(&hit, "AXSubrole")?.is_some_and(|s| s.downcast::<CFString>()
                    .is_none_or(|v| crate::screen::attended_agent::scoped::is_secure_role(&v.to_string()))) {
                return Err(PasswordFieldActive);
            }
            match attr(&hit, "AXEnabled")? {
                Some(v) if v.downcast::<CFBoolean>() == Some(CFBoolean::true_value()) => {}
                None if matches!(role.as_str(), "AXGroup" | "AXWindow" | "AXWebArea" | "AXStaticText" | "AXImage" | "AXCanvas") => {}
                _ => return Err(ViewChanged),
            }
            if let Some(at) = point { driver.hit(at)?; }
            driver.ready()?;
            Ok((hit, role))
        }

        #[derive(PartialEq)]
        pub(super) struct Target {
            hit: CFType,
            role: String,
            name: [Option<CFType>; 3],
            pub(super) control: Option<SurfaceRect>,
        }

        fn geometry(hit: &CFType, key: &'static str, kind: u32) -> Result<Option<[f64; 2]>, SurfaceError> {
            let Some(value) = attr(hit, key)? else { return Ok(None) };
            let mut pair = [0.0; 2];
            // SAFETY: CGPoint and CGSize are both pairs of CGFloat on macOS.
            if value.type_of() != unsafe { AXValueGetTypeID() }
                || !unsafe { AXValueGetValue(value.as_CFTypeRef(), kind, pair.as_mut_ptr().cast()) } {
                return Err(ViewChanged)
            }
            Ok(Some(pair))
        }

        pub(super) fn target(driver: &MacSurfaceDriver<'_>, at: Point) -> Result<Target, SurfaceError> {
            let (hit, role) = resolve(driver, Some(at))?;
            let name = [attr(&hit, "AXIdentifier")?, attr(&hit, "AXTitle")?, attr(&hit, "AXDescription")?];
            let named = name.iter().flatten().any(|v| v.downcast::<CFString>().is_some_and(|s| !s.to_string().trim().is_empty()));
            let control = if named && matches!(role.as_str(), "AXButton" | "AXCheckBox" | "AXRadioButton" | "AXSwitch"
                | "AXLink" | "AXRow" | "AXCell" | "AXMenuItem" | "AXTab" | "AXStaticText" | "AXImage") {
                geometry(&hit, "AXPosition", 1)?.zip(geometry(&hit, "AXSize", 2)?)
                    .map(|([x, y], [width, height])| SurfaceRect { x, y, width, height })
            } else { None };
            Ok(Target { hit, role, name, control })
        }

        pub(super) fn press(driver: &MacSurfaceDriver<'_>, at: Point) -> Result<Press, SurfaceError> {
            let (hit, role) = resolve(driver, Some(at))?;
            if !matches!(role.as_str(), "AXButton" | "AXCheckBox" | "AXRadioButton" | "AXSwitch" | "AXLink") {
                return Ok(Press::Unsupported);
            }
            let key = CFString::from_static_string("AXPress");
            if resolve(driver, Some(at))? != (hit.clone(), role) { return Err(ViewChanged) }
            // SAFETY: perform once on the very object just re-identified.
            match unsafe { AXUIElementPerformAction(hit.as_CFTypeRef(), key.as_concrete_TypeRef()) } {
                0 => Ok(Press::Sent),
                -25206 => Ok(Press::Unsupported), // kAXErrorActionUnsupported
                _ => Err(DispatchUncertain),
            }
        }

        fn selection(hit: &CFType) -> Result<(String, usize, usize), SurfaceError> {
            let value = string(hit, "AXValue")?;
            let range = attr(hit, "AXSelectedTextRange")?.ok_or(InvalidKeyboard)?;
            let mut pair = [0isize; 2];
            // SAFETY: kAXValueCFRangeType writes two consecutive CFIndex values.
            if range.type_of() != unsafe { AXValueGetTypeID() }
                || !unsafe { AXValueGetValue(range.as_CFTypeRef(), 4, pair.as_mut_ptr().cast()) }
                || pair[0] < 0 || pair[1] < 0 { return Err(InvalidKeyboard) }
            let (start, end) = (pair[0] as usize, pair[0].checked_add(pair[1]).ok_or(InvalidKeyboard)? as usize);
            if end > value.encode_utf16().count() { return Err(InvalidKeyboard) }
            Ok((value, start, end))
        }

        pub(super) fn insert(driver: &MacSurfaceDriver<'_>, text: &str, physical: impl FnOnce(&dyn Fn() -> Outcome) -> Outcome) -> Outcome {
            let (hit, role) = resolve(driver, None)?;
            if !matches!(role.as_str(), "AXTextField" | "AXTextArea") { return Err(InvalidKeyboard) }
            let old = selection(&hit)?;
            let mut expected = old.0.encode_utf16().collect::<Vec<_>>();
            expected.splice(old.1..old.2, text.encode_utf16());
            let expected = String::from_utf16(&expected).map_err(|_| InvalidKeyboard)?;
            let key = CFString::from_static_string("AXSelectedText");
            let value = CFString::new(text);
            if selection(&hit)? != old || resolve(driver, None)?.0 != hit { return Err(ViewChanged) }
            // SAFETY: both strings and the focused element outlive the one AX write.
            match unsafe { AXUIElementSetAttributeValue(hit.as_CFTypeRef(), key.as_concrete_TypeRef(), value.as_CFTypeRef()) } {
                0 => {}
                -25205 if selection(&hit)? == old && resolve(driver, None)?.0 == hit => physical(&|| {
                    if resolve(driver, None)?.0 != hit { return Err(ViewChanged) }
                    driver.ready()
                })?,
                _ => return Err(DispatchUncertain),
            }
            for attempt in 0..2 {
                if attempt != 0 { thread::sleep(Duration::from_millis(80)); }
                if resolve(driver, None).is_ok_and(|(node, _)| node == hit)
                    && selection(&hit).is_ok_and(|(value, a, b)| value == expected && a == b && a == old.1 + text.encode_utf16().count()) {
                    return Ok(());
                }
            }
            Err(DispatchUncertain)
        }
    }

    fn mouse(source: &CGEventSource, kind: CGEventType, at: Point, count: i64) -> Result<CGEvent, SurfaceError> {
        let event = CGEvent::new_mouse_event(source.clone(), kind, CGPoint::new(at.0, at.1), CGMouseButton::Left)
            .map_err(|()| SurfaceError::DriverUnavailable)?;
        event.set_integer_value_field(EventField::MOUSE_EVENT_CLICK_STATE, count);
        Ok(event)
    }

    fn motion(source: &CGEventSource, at: Point) -> Result<CGEvent, SurfaceError> {
        mouse(source, CGEventType::MouseMoved, at, 0)
    }

    #[test]
    fn hover_event_has_no_button_transition_or_click_count() {
        let source = CGEventSource::new(CGEventSourceStateID::Private).unwrap();
        let event = motion(&source, (20., 30.)).unwrap();
        assert!(matches!(event.get_type(), CGEventType::MouseMoved));
        assert_eq!(event.get_integer_value_field(EventField::MOUSE_EVENT_CLICK_STATE), 0);
    }

    /// Only a balancing up may pass a takeover. The OS can still refuse a posted release.
    fn post(event: &CGEvent, release: bool) -> Outcome {
        event.set_integer_value_field(EventField::EVENT_SOURCE_USER_DATA, attended_mac::OWN_INPUT_MARK);
        check(release)?;
        event.post(CGEventTapLocation::HID);
        Ok(())
    }

    pub(super) fn code(key: &str) -> Option<u16> {
        // ANSI hardware positions. Text uses Unicode events independently of the layout.
        const LETTERS: [u16; 26] = [0,11,8,2,14,3,5,4,34,38,40,37,46,45,31,35,12,15,1,17,32,9,13,7,16,6];
        const DIGITS: [u16; 10] = [29,18,19,20,21,23,22,26,28,25];
        match key.as_bytes() {
            [c @ b'a'..=b'z'] => Some(LETTERS[usize::from(*c - b'a')]),
            [c @ b'0'..=b'9'] => Some(DIGITS[usize::from(*c - b'0')]),
            _ => Some(match key {
                "enter" => 36, "tab" => 48, "escape" => 53, "backspace" => 51, "delete" => 117, "space" => 49,
                "left" => 123, "right" => 124, "up" => 126, "down" => 125, "home" => 115, "end" => 119,
                "pageup" => 116, "pagedown" => 121, "f1" => 122, "f2" => 120, "f3" => 99, "f4" => 118,
                "f5" => 96, "f6" => 97, "f7" => 98, "f8" => 100, "f9" => 101, "f10" => 109, "f11" => 103,
                "f12" => 111, _ => return None,
            }),
        }
    }

    fn release(event: &CGEvent) -> Outcome { post(event, true) }

    fn hold(held: &mut Held<CGEvent>, down: CGEvent, up: CGEvent) -> Outcome {
        check(false)?;
        held.ups.push(up);
        down.set_integer_value_field(EventField::EVENT_SOURCE_USER_DATA, attended_mac::OWN_INPUT_MARK);
        down.post(CGEventTapLocation::HID);
        Ok(())
    }

    fn key_down(source: &CGEventSource, held: &mut Held<CGEvent>, code: u16, before: Flags, after: Flags, text: &[u16]) -> Outcome {
        let event = |down, flags| {
            let event = CGEvent::new_keyboard_event(source.clone(), code, down).map_err(|_| SurfaceError::DriverUnavailable)?;
            event.set_flags(flags);
            if !text.is_empty() { event.set_string_from_utf16_unchecked(text); }
            Ok::<_, SurfaceError>(event)
        };
        hold(held, event(true, after)?, event(false, before)?)
    }

    fn path(from: Point, to: Point) -> Result<Vec<Point>, SurfaceError> {
        let steps = ((to.0 - from.0).hypot(to.1 - from.1) / 30.0).ceil() as usize;
        let points = eased_steps(from, to, steps);
        if points.is_empty() { return Err(SurfaceError::InvalidPoint); }
        Ok(points)
    }

    impl<'a> MacSurfaceDriver<'a> {
        pub fn new(anchor: &'a SurfaceAnchor, owner: Program, facts: &'a dyn Fn(bool) -> Result<SurfaceFacts, SurfaceError>) -> Self {
            Self { anchor: anchor.clone(), owner, facts, interrupted: &|| false }
        }

        pub(in crate::screen) fn with_interruption(mut self, interrupted: &'a dyn Fn() -> bool) -> Self {
            self.interrupted = interrupted;
            self
        }

        fn ready(&self) -> Outcome { self.ready_with(Flags::empty()) }

        fn ready_with(&self, held: Flags) -> Outcome {
            check(false)?;
            if remaining_ms() == 0 { return Err(SurfaceError::DeadlineExceeded) }
            let modifiers = Flags::CGEventFlagCommand | Flags::CGEventFlagAlternate | Flags::CGEventFlagControl | Flags::CGEventFlagShift;
            // SAFETY: HID state is a read-only query of physical flags.
            if (self.interrupted)() || unsafe { CGEventSourceFlagsState(1) } & (modifiers - held).bits() != 0 {
                return Err(SurfaceError::TakeoverDetected)
            }
            Ok(())
        }

        fn keyboard_focus(&self, held: Flags) -> Outcome {
            self.ready_with(held)?;
            let windows = screen::windows_on_screen().map_err(|_| SurfaceError::DriverUnavailable)?;
            let front = windows.iter().find(|w| w.is_app_window()).ok_or(SurfaceError::NotForeground)?;
            if front.id != self.anchor.window_id || front.pid != self.owner.pid { return Err(SurfaceError::NotForeground); }
            Ok(())
        }

        fn hit(&self, point: Point) -> Outcome {
            self.check_hit(point, false)
        }

        fn check_hit(&self, point: Point, hover: bool) -> Outcome {
            let windows = screen::windows_on_screen().map_err(|_| SurfaceError::DriverUnavailable)?;
            let w = screen::at(&windows, point.0, point.1).ok_or(SurfaceError::NotForeground)?;
            if w.is_cursios() { return Err(SurfaceError::CursioOwnWindow); }
            if w.id != self.anchor.window_id || w.pid != self.owner.pid { return Err(SurfaceError::NotForeground); }
            self.ready()?;
            let b = self.anchor.bounds;
            if (w.x, w.y, w.width, w.height) != (b.x, b.y, b.width, b.height) { return Err(SurfaceError::BoundsMoved); }
            if display(b) != Some((self.anchor.display_id, self.anchor.scale_factor)) { return Err(SurfaceError::DisplayChanged) }
            if hover {
                if windows.iter().find(|row| row.is_app_window()).is_none_or(|front| front.id != w.id) {
                    return Err(SurfaceError::NotForeground);
                }
            }
            Ok(())
        }

        fn approach(&self, at: Point) -> Result<CGEventSource, SurfaceError> {
            self.ready()?;
            self.hit(at)?;
            let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState).map_err(|()| SurfaceError::DriverUnavailable)?;
            let here = CGEvent::new(source.clone()).map_err(|()| SurfaceError::DriverUnavailable)?.location();
            super::approach_samples(path((here.x, here.y), at)?, || self.ready(), |point|
                post(&motion(&source, point)?, false))?;
            Ok(source)
        }

        fn recheck(&mut self, at: Point) -> Outcome {
            self.ready()?;
            let live = self.observe()?;
            validate_anchor(&self.anchor, &live)?;
            self.check_hit(at, true)
        }

        fn clicks(&mut self, at: Point, double: bool) -> Outcome {
            let target = access::target(self, at)?;
            let source = self.approach(at)?;
            let anchor = self.anchor.clone();
            FrameGate::taps(double, |count, hover| {
                FrameGate::click_sample(&anchor, at, target.control, hover, || self.recheck(at))?;
                if access::target(self, at)? != target { return Err(SurfaceError::ViewChanged) }
                self.check_hit(at, true)?;
                self.press(&source, at, count, &[])
            })
        }

        fn press(&self, source: &CGEventSource, at: Point, count: i64, drag: &[Point]) -> Outcome {
            // Reserve the release before pressing so construction failure cannot strand a drag.
            let up = mouse(source, CGEventType::LeftMouseUp, at, count)?;
            let mut held = Held::new(release);
            self.ready()?;
            hold(&mut held, mouse(source, CGEventType::LeftMouseDown, at, count)?, up)?;
            let mut last = at;
            let motion = (|| {
                for &point in drag {
                    thread::sleep(Duration::from_millis(10));
                    check(false)?;
                    self.hit(point)?;
                    post(&mouse(source, CGEventType::LeftMouseDragged, point, count)?, false)?;
                    last = point;
                }
                self.ready()
            })();
            let location = if taken() || (self.interrupted)() {
                CGEvent::new(source.clone()).ok().map(|event| event.location())
            } else { None };
            held.ups[0].set_location(location.unwrap_or_else(|| CGPoint::new(last.0, last.1)));
            held.finish()?;
            motion
        }
    }

    impl SurfaceDriver for MacSurfaceDriver<'_> {
        fn observe(&mut self) -> Result<LiveSurface, SurfaceError> {
            Ok(sample_live_surface(self.anchor.window_id, self.owner, (self.facts)(false)?))
        }

        fn observe_after_step(&mut self) -> Result<LiveSurface, SurfaceError> {
            let live = sample_live_surface(self.anchor.window_id, self.owner, (self.facts)(true)?);
            // The final hit check after pointer motion uses this same hash.
            self.anchor = super::super::frame_gate::FrameGate::after_step(&self.anchor, &live)?;
            Ok(live)
        }

        fn takeover(&mut self) -> bool { taken() || (self.interrupted)() }

        fn type_text(&mut self, text: &str) -> Outcome {
            check_text(text)?;
            access::insert(self, text, |current| {
                let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState).map_err(|_| SurfaceError::DriverUnavailable)?;
                let mut held = Held::new(release);
                super::type_scalars(text, current, |c| {
                    key_down(&source, &mut held, 0, Flags::empty(), Flags::empty(), c.encode_utf16(&mut [0; 2]))?;
                    held.finish()
                })
            })
        }

        fn press_key(&mut self, key: &str, modifiers: &[String]) -> Outcome {
            check_key(key, modifiers)?;
            let key = code(key).ok_or(SurfaceError::InvalidKeyboard)?;
            let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState).map_err(|_| SurfaceError::DriverUnavailable)?;
            let mut held = Held::new(release);
            let mut flags = Flags::empty();
            for modifier in modifiers {
                let (code, flag) = match modifier.as_str() {
                    "cmd" => (55, Flags::CGEventFlagCommand),
                    "ctrl" => (59, Flags::CGEventFlagControl),
                    "alt" => (58, Flags::CGEventFlagAlternate),
                    "shift" => (56, Flags::CGEventFlagShift),
                    _ => return Err(SurfaceError::InvalidKeyboard),
                };
                self.ready_with(flags)?;
                key_down(&source, &mut held, code, flags, flags | flag, &[])?;
                flags |= flag;
            }
            self.keyboard_focus(flags)?;
            key_down(&source, &mut held, key, flags, flags, &[])?;
            held.finish()
        }

        fn hover(&mut self, at: Point) -> Outcome {
            check(false)?;
            self.check_hit(at, true)?;
            let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState).map_err(|_| SurfaceError::DriverUnavailable)?;
            let here = CGEvent::new(source.clone()).map_err(|_| SurfaceError::DriverUnavailable)?.location();
            // The pointer may start on the approval strip. Only post moves inside the leased window.
            let b = self.anchor.bounds;
            let start = (here.x.clamp(b.x, (b.right() - 1.0).max(b.x)), here.y.clamp(b.y, (b.bottom() - 1.0).max(b.y)));
            glide(path(start, at)?, |point| {
                self.check_hit(point, true)?;
                post(&motion(&source, point)?, false)
            })
        }

        fn native_press(&mut self, at: Point) -> Result<crate::screen::attended_visual::delivery::Press, SurfaceError> {
            access::press(self, at)
        }

        fn click(&mut self, at: Point) -> Outcome {
            self.clicks(at, false)
        }

        fn double_click(&mut self, at: Point) -> Outcome {
            self.clicks(at, true)
        }

        fn drag(&mut self, from: Point, to: Point) -> Outcome {
            let points = path(from, to)?;
            self.hit(to)?;
            let source = self.approach(from)?;
            self.recheck(from)?;
            self.press(&source, from, 1, &points)
        }

        fn scroll(&mut self, at: Point, delta_y: i32) -> Outcome {
            if delta_y == 0 { return Err(SurfaceError::InvalidScroll); }
            let source = self.approach(at)?;
            self.recheck(at)?;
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
    fn approach_stops_at_the_first_cancelled_sample_and_releases_a_hold() {
        use super::super::delivery::Held;
        use std::cell::Cell;
        thread_local! { static RELEASES: Cell<usize> = const { Cell::new(0) }; }
        let mut moves = 0;
        let mut checks = 0;
        let mut held = Held::new(|_: &()| { RELEASES.set(RELEASES.get() + 1); Ok(()) });
        held.ups.push(());
        let result = approach_samples(eased_steps((0., 0.), (90., 0.), 4), || {
            checks += 1;
            if checks == 2 { Err(SurfaceError::TakeoverDetected) } else { Ok(()) }
        }, |_| { moves += 1; Ok(()) });
        drop(held);
        assert_eq!(result, Err(SurfaceError::TakeoverDetected));
        assert_eq!((moves, RELEASES.take()), (1, 1));
    }

    #[test]
    fn typing_stops_between_scalars_and_never_retries_a_partial_write() {
        let mut checks = 0;
        let mut sent = String::new();
        let result = type_scalars("𐐷ab", || {
            checks += 1;
            if checks == 2 { Err(SurfaceError::TakeoverDetected) } else { Ok(()) }
        }, |c| { sent.push(c); Ok(()) });
        assert_eq!(sent, "𐐷");
        assert_eq!(result, Err(SurfaceError::DispatchUncertain));
        assert_eq!(type_scalars("a", || Err(SurfaceError::TakeoverDetected), |_| panic!()),
            Err(SurfaceError::TakeoverDetected));
    }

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

    // A secure-input transition must still allow the release of a previously posted down.
    #[test]
    fn only_balancing_releases_survive_interruption() {
        assert_eq!(permission(true, true, true, false), Err(SurfaceError::PasswordFieldActive));
        assert_eq!(permission(false, false, true, false), Err(SurfaceError::DriverUnavailable));
        assert_eq!(permission(false, true, true, false), Err(SurfaceError::TakeoverDetected));
        assert_eq!(permission(false, true, false, false), Ok(()));
        assert_eq!(permission(false, true, true, true), Ok(()));
        assert_eq!(permission(true, false, true, true), Ok(()));
    }

    #[test]
    fn quartz_maps_every_approved_key() {
        for key in super::super::plan::NAMED_KEYS { assert!(native::code(key).is_some()); }
        assert_eq!(native::code("a"), Some(0));
        assert_eq!(native::code("9"), Some(25));
        assert_eq!(native::code("f12"), Some(111));
        assert_eq!(native::code("unknown"), None);
    }
}
