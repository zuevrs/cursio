//! Pointer and keyboard delivery for an approved surface. The host resolves the ticket to a native window.
use super::plan::{Point, SurfaceAnchor, SurfaceError, SurfaceRect};

pub const OWN_INPUT_EXTRA_INFO: usize = 0x4355_5253_494F_u64 as usize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VirtualDesktop {
    pub origin_x: i32,
    pub origin_y: i32,
    pub width: i32,
    pub height: i32,
}

// Visual lines increase downwards. Windows wheel detents increase upwards.
#[cfg(any(test, all(windows, feature = "windows-automation")))]
fn wheel_data(lines: i32) -> i32 {
    const WHEEL_DELTA: i32 = 120;
    lines.saturating_mul(-WHEEL_DELTA)
}

#[test]
fn wheel_detents_match_visual_lines_and_saturate_before_packing() {
    assert_eq!(wheel_data(1), -120);
    assert_eq!(wheel_data(-2), 240);
    assert_eq!(wheel_data(0), 0);
    assert_eq!(wheel_data(i32::MIN), i32::MAX);
    assert_eq!(wheel_data(i32::MAX), i32::MIN);
}

type Pixel = (i32, i32);

/// The Windows host reports physical bounds. Keep its virtual desktop origin and convert local offsets once.
pub(in crate::screen) fn window_points(rect: SurfaceRect, scale: f64) -> SurfaceRect {
    SurfaceRect { width: rect.width / scale, height: rect.height / scale, ..rect }
}

pub fn to_absolute_input(desktop: VirtualDesktop, px_x: i32, px_y: i32) -> Result<Pixel, SurfaceError> {
    fn axis(pixel: i32, origin: i32, length: i32) -> Result<i32, SurfaceError> {
        let index = i64::from(pixel) - i64::from(origin);
        let count = i64::from(length);
        if index < 0 || index >= count { return Err(SurfaceError::InvalidPoint); }
        if index == 0 { return Ok(0); }
        // Windows decodes a coordinate by flooring its product with the extent divided by 65536.
        // Choose the middle of the integer interval that lands on this pixel. Some huge layouts have gaps.
        let first = (index * 65536 + count - 1) / count;
        let last = ((index + 1) * 65536 - 1) / count;
        if first > last { return Err(SurfaceError::InvalidPoint); }
        Ok(if index + 1 == count { 65535 } else { ((first + last + 1) / 2) as i32 })
    }
    if desktop.width <= 0 || desktop.height <= 0 { return Err(SurfaceError::InvalidBounds); }
    Ok((axis(px_x, desktop.origin_x, desktop.width)?, axis(px_y, desktop.origin_y, desktop.height)?))
}

fn physical(anchor: &SurfaceAnchor, origin: Pixel, at: Point) -> Result<Pixel, SurfaceError> {
    let axis = |value: f64, start: f64, extent: f64, base: i32| {
        if !(start..=start + extent).contains(&value) { return Err(SurfaceError::InvalidPoint); }
        let pixel = f64::from(base) + ((value - start) * anchor.scale_factor).round();
        if !(f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(&pixel) { return Err(SurfaceError::InvalidPoint); }
        Ok(pixel as i32)
    };
    let b = anchor.bounds;
    Ok((axis(at.0, b.x, b.width, origin.0)?, axis(at.1, b.y, b.height, origin.1)?))
}

pub fn drag_points(from: Pixel, to: Pixel, steps: u32) -> impl Iterator<Item = Pixel> {
    let steps = steps.max(1);
    (0..=steps).map(move |step| {
        let t = f64::from(step) / f64::from(steps);
        let eased = t * t * (3.0 - 2.0 * t);
        let between = |a: i32, b: i32| (f64::from(a) + (f64::from(b) - f64::from(a)) * eased).round() as i32;
        (between(from.0, to.0), between(from.1, to.1))
    })
}

/// Keep both UTF-16 units of a supplementary scalar in one submission.
/// Count only completely accepted scalars and never replay a partial pair.
#[cfg(any(test, all(windows, feature = "windows-automation")))]
fn unicode_chunks(text: &str, mut ready: impl FnMut() -> Result<(), SurfaceError>,
    mut send: impl FnMut(char) -> Result<(), usize>) -> Result<(), (SurfaceError, usize, usize)>
{
    for (completed, c) in text.chars().enumerate() {
        if let Err(error) = ready() { return Err((error, completed, 0)) }
        if let Err(events) = send(c) { return Err((SurfaceError::DriverUnavailable, completed, events)) }
    }
    Ok(())
}

#[test]
fn cancellation_or_a_modifier_between_scalars_stops_before_the_next_down() {
    let mut checks = 0;
    let mut sent = String::new();
    let result = unicode_chunks("a𐐷бc", || {
        checks += 1;
        if checks == 3 { Err(SurfaceError::TakeoverDetected) } else { Ok(()) }
    }, |c| { sent.push(c); Ok(()) });
    assert_eq!(sent, "a𐐷");
    assert_eq!(result, Err((SurfaceError::TakeoverDetected, 2, 0)));
    let partial = unicode_chunks("a𐐷бc", || Ok(()), |c| if c == '𐐷' { Err(3) } else { Ok(()) });
    assert_eq!(partial, Err((SurfaceError::DriverUnavailable, 1, 3)));
}

#[cfg(all(windows, feature = "windows-automation"))]
pub use native::WinSurfaceDriver;

#[cfg(all(windows, feature = "windows-automation"))]
mod native {
    use super::*;
    use super::super::{delivery::{Held, SurfaceDriver, glide}, plan::{LiveSurface, check_key, check_text}};
    use std::{ffi::c_void, mem::{size_of, size_of_val}, time::Duration};
    use windows::Win32::{
        Foundation::{HWND, POINT, RECT},
        UI::{HiDpi::GetDpiForWindow, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    };

    // The crate does not enable Win32_System_StationsAndDesktops.
    #[link(name = "user32")]
    unsafe extern "system" {
        fn OpenInputDesktop(flags: u32, inherit: i32, access: u32) -> isize;
        fn GetUserObjectInformationW(handle: isize, index: i32, data: *mut c_void, bytes: u32, needed: *mut u32) -> i32;
        fn CloseDesktop(handle: isize) -> i32;
    }

    fn default_desktop() -> bool {
        let mut name = [0u16; 64];
        let mut bytes = 0;
        // SAFETY: request DESKTOP_READOBJECTS, read UOI_NAME into the sized buffer and close our handle.
        unsafe {
            let handle = OpenInputDesktop(0, 0, 1);
            if handle == 0 { return false; }
            let ok = GetUserObjectInformationW(handle, 2, name.as_mut_ptr().cast(), size_of_val(&name) as u32, &mut bytes);
            CloseDesktop(handle);
            ok != 0 && bytes == 16 && name[7] == 0 && String::from_utf16_lossy(&name[..7]).eq_ignore_ascii_case("Default")
        }
    }

    fn desktop() -> VirtualDesktop {
        // SAFETY: these four system metrics take no pointers.
        unsafe {
            VirtualDesktop {
                origin_x: GetSystemMetrics(SM_XVIRTUALSCREEN), origin_y: GetSystemMetrics(SM_YVIRTUALSCREEN),
                width: GetSystemMetrics(SM_CXVIRTUALSCREEN), height: GetSystemMetrics(SM_CYVIRTUALSCREEN),
            }
        }
    }

    fn mouse(flags: MOUSE_EVENT_FLAGS, (dx, dy): Pixel, data: u32) -> INPUT {
        let mouse = MOUSEINPUT { dx, dy, mouseData: data, dwFlags: flags, time: 0, dwExtraInfo: OWN_INPUT_EXTRA_INFO };
        INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: mouse } }
    }

    fn motion(absolute: Pixel) -> INPUT {
        mouse(MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK, absolute, 0)
    }

    #[test]
    fn hover_event_contains_only_absolute_motion_on_the_virtual_desktop() {
        let event = motion((123, 456));
        assert_eq!(event.r#type, INPUT_MOUSE);
        // SAFETY: the discriminator above identifies a mouse event.
        let input = unsafe { event.Anonymous.mi };
        assert_eq!(input.dwFlags, MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK);
        assert_eq!(input.dwExtraInfo, OWN_INPUT_EXTRA_INFO);
    }

    fn submit(events: &[INPUT]) -> usize {
        // SAFETY: each constructor sets the union member corresponding to the input type.
        unsafe { SendInput(events, size_of::<INPUT>() as i32) as usize }
    }

    fn single(event: &INPUT) -> Result<(), SurfaceError> {
        if submit(std::slice::from_ref(event)) == 1 { Ok(()) } else { Err(SurfaceError::DriverUnavailable) }
    }

    fn send(flags: MOUSE_EVENT_FLAGS, at: Pixel, data: u32) -> Result<(), SurfaceError> {
        single(&mouse(flags, at, data))
    }

    fn press() -> Result<Held<INPUT>, SurfaceError> {
        let mut held = Held::new(single);
        send(MOUSEEVENTF_LEFTDOWN, (0, 0), 0)?;
        held.ups.push(mouse(MOUSEEVENTF_LEFTUP, (0, 0), 0));
        Ok(held)
    }

    fn keyboard(vk: VIRTUAL_KEY, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
        let key = KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: OWN_INPUT_EXTRA_INFO };
        INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: key } }
    }

    fn virtual_key(key: &str) -> Option<VIRTUAL_KEY> {
        Some(match key {
            "cmd" => VK_LWIN, "ctrl" => VK_CONTROL, "alt" => VK_MENU, "shift" => VK_SHIFT,
            "enter" => VK_RETURN, "tab" => VK_TAB, "escape" => VK_ESCAPE, "backspace" => VK_BACK,
            "delete" => VK_DELETE, "space" => VK_SPACE, "left" => VK_LEFT, "right" => VK_RIGHT,
            "up" => VK_UP, "down" => VK_DOWN, "home" => VK_HOME, "end" => VK_END,
            "pageup" => VK_PRIOR, "pagedown" => VK_NEXT,
            _ if key.len() == 1 && key.as_bytes()[0].is_ascii_alphanumeric() =>
                VIRTUAL_KEY(u16::from(key.as_bytes()[0].to_ascii_uppercase())),
            _ => {
                let number = key.strip_prefix('f')?.parse::<u16>().ok()?;
                if !(1..=12).contains(&number) { return None; }
                VIRTUAL_KEY(VK_F1.0 + number - 1)
            }
        })
    }

    fn chord(key: &str, modifiers: &[String]) -> Result<Vec<INPUT>, SurfaceError> {
        check_key(key, modifiers)?;
        let mut events = Vec::with_capacity(2 * (modifiers.len() + 1));
        for name in modifiers.iter().map(String::as_str).chain(std::iter::once(key)) {
            let vk = virtual_key(name).ok_or(SurfaceError::InvalidKeyboard)?;
            let extended = matches!(vk, VK_LWIN | VK_PRIOR | VK_NEXT | VK_END | VK_HOME | VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN | VK_DELETE);
            events.push(keyboard(vk, 0, if extended { KEYEVENTF_EXTENDEDKEY } else { KEYBD_EVENT_FLAGS(0) }));
        }
        for i in (0..events.len()).rev() {
            // SAFETY: all entries above are keyboard downs.
            let mut up = events[i];
            unsafe { up.Anonymous.ki.dwFlags |= KEYEVENTF_KEYUP; }
            events.push(up);
        }
        Ok(events)
    }

    fn unicode(c: char) -> Vec<INPUT> {
        let mut events = Vec::with_capacity(4);
        for &unit in c.encode_utf16(&mut [0; 2]).iter() {
            events.push(keyboard(VIRTUAL_KEY(0), unit, KEYEVENTF_UNICODE));
            events.push(keyboard(VIRTUAL_KEY(0), unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP));
        }
        events
    }

    /// Both chords and Unicode pairs are nested. Only accepted downs without
    /// matching ups need cleanup. Never submit the unsent tail.
    fn batch(events: &[INPUT], send: impl FnOnce(&[INPUT]) -> usize, release: fn(&INPUT) -> Result<(), SurfaceError>)
        -> Result<(), SurfaceError>
    {
        let mut held = Held::new(release);
        let sent = send(events);
        if sent == events.len() { return Ok(()); }
        for mut event in events.iter().copied().take(sent) {
            // SAFETY: only keyboard batches enter this function.
            unsafe {
                if event.Anonymous.ki.dwFlags.contains(KEYEVENTF_KEYUP) {
                    held.ups.pop();
                } else {
                    event.Anonymous.ki.dwFlags |= KEYEVENTF_KEYUP;
                    held.ups.push(event);
                }
            }
        }
        Err(SurfaceError::DriverUnavailable)
    }

    pub struct WinSurfaceDriver<'a> {
        hwnd: HWND,
        pid: u32,
        origin: Pixel,
        layout: VirtualDesktop,
        sample: &'a mut dyn FnMut(bool) -> Result<LiveSurface, SurfaceError>,
        interrupted: &'a dyn Fn() -> bool,
        anchor: Option<SurfaceAnchor>,
    }

    impl<'a> WinSurfaceDriver<'a> {
        /// Bind one lease. The interruption latch includes physical left clicks during a synthetic hold,
        /// pointer motion, and lease revocation. Keep it armed through the executor's final check.
        pub fn new(hwnd: HWND, pid: u32, origin: Pixel,
            sample: &'a mut dyn FnMut(bool) -> Result<LiveSurface, SurfaceError>, interrupted: &'a dyn Fn() -> bool) -> Self {
            Self { hwnd, pid, origin, layout: desktop(), sample, interrupted, anchor: None }
        }

        fn busy(&self, dragging: bool) -> bool {
            // SAFETY: query only virtual key codes. Skip the injected hold while the guard owns it.
            (self.interrupted)() || (1..=254).any(|key| {
                !(dragging && key == i32::from(VK_LBUTTON.0)) && unsafe { GetAsyncKeyState(key) < 0 }
            }) || (self.interrupted)()
        }

        fn keyboard_ready(&self) -> Result<(), SurfaceError> {
            if self.anchor.is_none() { return Err(SurfaceError::WindowGone); }
            if !default_desktop() { return Err(SurfaceError::PasswordFieldActive); }
            let mut pid = 0;
            // SAFETY: the borrowed handle is checked against the foreground window and its owner.
            unsafe {
                if GetForegroundWindow() != self.hwnd { return Err(SurfaceError::NotForeground); }
                if GetWindowThreadProcessId(self.hwnd, Some(&mut pid)) == 0 || pid != self.pid {
                    return Err(SurfaceError::WindowMismatch);
                }
            }
            if self.busy(false) { return Err(SurfaceError::TakeoverDetected); }
            if super::super::delivery::remaining_ms() == 0 { return Err(SurfaceError::DeadlineExceeded) }
            Ok(())
        }

        fn pixel(&self, at: Point) -> Result<Pixel, SurfaceError> {
            physical(self.anchor.as_ref().ok_or(SurfaceError::WindowGone)?, self.origin, at)
        }

        fn check(&self, at: Pixel, dragging: bool, positioned: bool) -> Result<(), SurfaceError> {
            use SurfaceError::*;
            let anchor = self.anchor.as_ref().ok_or(WindowGone)?;
            if !default_desktop() { return Err(DriverUnavailable); }
            if desktop() != self.layout { return Err(DisplayChanged); }
            let mut pid = 0;
            let mut rect = RECT::default();
            let point = POINT { x: at.0, y: at.1 };
            // SAFETY: handles are borrowed, and each output points to initialized local storage.
            unsafe {
                if GetWindowThreadProcessId(self.hwnd, Some(&mut pid)) == 0 || pid == 0 { return Err(WindowGone); }
                if pid == std::process::id() { return Err(CursioOwnWindow); }
                if pid != self.pid { return Err(WindowMismatch); }
                GetWindowRect(self.hwnd, &mut rect).map_err(|_| WindowGone)?;
                if f64::from(GetDpiForWindow(self.hwnd)) / 96.0 != anchor.scale_factor { return Err(ScaleChanged); }
                let size = |length: f64| (length * anchor.scale_factor).round();
                if (rect.left, rect.top) != self.origin
                    || f64::from(rect.right) - f64::from(rect.left) != size(anchor.bounds.width)
                    || f64::from(rect.bottom) - f64::from(rect.top) != size(anchor.bounds.height) {
                    return Err(BoundsMoved);
                }
                if !(rect.left..rect.right).contains(&at.0) || !(rect.top..rect.bottom).contains(&at.1) { return Err(InvalidPoint); }
                if GetAncestor(WindowFromPhysicalPoint(point), GA_ROOT) != self.hwnd { return Err(WindowMismatch); }
                if positioned {
                    let mut cursor = POINT::default();
                    GetPhysicalCursorPos(&mut cursor).map_err(|_| DriverUnavailable)?;
                    if (cursor.x, cursor.y) != at { return Err(TakeoverDetected); }
                }
                if GetForegroundWindow() != self.hwnd { return Err(NotForeground); }
            }
            if self.busy(dragging) { return Err(TakeoverDetected); }
            if super::super::delivery::remaining_ms() == 0 { return Err(DeadlineExceeded) }
            Ok(())
        }

        fn move_to(&self, at: Pixel, dragging: bool) -> Result<(), SurfaceError> {
            let absolute = to_absolute_input(self.layout, at.0, at.1)?;
            self.check(at, dragging, false)?;
            single(&motion(absolute))
        }

        fn recheck(&mut self) -> Result<(), SurfaceError> {
            let expected = self.anchor.clone().ok_or(SurfaceError::FrameStale)?;
            let live = (self.sample)(false)?;
            super::super::plan::validate_anchor(&expected, &live)
        }

        fn tap(&self, at: Pixel) -> Result<(), SurfaceError> {
            self.check(at, false, true)?;
            press()?.finish()
        }
    }

    mod access {
        use super::*;
        use windows::Win32::{System::Com::*, UI::Accessibility::*};
        use crate::screen::attended_visual::delivery::{Press, remaining_ms};
        use SurfaceError::*;

        struct Apartment;
        impl Drop for Apartment {
            fn drop(&mut self) {
                // SAFETY: balances exactly one successful initialization on this worker.
                unsafe { CoUninitialize() }
            }
        }

        fn client() -> Result<(Apartment, IUIAutomation2), SurfaceError> {
            // SAFETY: apartment and all interfaces remain on the dispatch worker.
            unsafe {
                CoInitializeEx(None, COINIT_MULTITHREADED).ok().map_err(|_| DriverUnavailable)?;
                let apartment = Apartment;
                let client: IUIAutomation2 = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)
                    .map_err(|_| DriverUnavailable)?;
                client.SetTransactionTimeout(250).map_err(|_| DriverUnavailable)?;
                client.SetConnectionTimeout(250).map_err(|_| DriverUnavailable)?;
                Ok((apartment, client))
            }
        }

        fn resolve(driver: &WinSurfaceDriver<'_>, client: &IUIAutomation2, at: Option<Pixel>)
            -> Result<IUIAutomationElement, SurfaceError>
        {
            driver.keyboard_ready()?;
            // SAFETY: compare the raw parent chain with this exact HWND. A
            // process alone can host several overlapping windows.
            unsafe {
                let root = client.ElementFromHandle(driver.hwnd).map_err(|_| WindowGone)?;
                let node = match at {
                    Some((x,y)) => client.ElementFromPoint(POINT { x, y }),
                    None => client.GetFocusedElement(),
                }.map_err(|_| ViewChanged)?;
                let walker = client.RawViewWalker().map_err(|_| DriverUnavailable)?;
                let mut parent = node.clone();
                for _ in 0..=crate::screen::tree::MOST_TREE_DEPTH {
                    if parent.CurrentProcessId().ok() != Some(driver.pid as i32) { return Err(WindowMismatch) }
                    if !parent.CurrentIsPassword().is_ok_and(|v| !v.as_bool()) { return Err(PasswordFieldActive) }
                    if !parent.CurrentIsEnabled().is_ok_and(|v| v.as_bool()) { return Err(ViewChanged) }
                    if client.CompareElements(&root, &parent).is_ok_and(|v| v.as_bool()) {
                        if remaining_ms() == 0 { return Err(DeadlineExceeded) }
                        if let Some(pixel) = at { driver.check(pixel, false, false)?; }
                        else if !node.CurrentHasKeyboardFocus().is_ok_and(|v| v.as_bool()) { return Err(InvalidKeyboard) }
                        return Ok(node)
                    }
                    parent = walker.GetParentElement(&parent).map_err(|_| WindowMismatch)?;
                }
            }
            Err(WindowMismatch)
        }

        #[derive(PartialEq)]
        struct Target {
            role: UIA_CONTROLTYPE_ID,
            name: String,
            id: String,
            rect: RECT,
        }

        impl Target {
            fn read(node: &IUIAutomationElement) -> Result<Self, SurfaceError> {
                // SAFETY: the element belongs to this worker's active apartment.
                unsafe {
                    Ok(Self {
                        role: node.CurrentControlType().map_err(|_| ViewChanged)?,
                        name: node.CurrentName().map_err(|_| ViewChanged)?.to_string(),
                        id: node.CurrentAutomationId().map_err(|_| ViewChanged)?.to_string(),
                        rect: node.CurrentBoundingRectangle().map_err(|_| ViewChanged)?,
                    })
                }
            }

            fn control(&self, anchor: &SurfaceAnchor, origin: Pixel) -> Option<SurfaceRect> {
                if self.name.trim().is_empty() && self.id.trim().is_empty() { return None }
                if ![UIA_ButtonControlTypeId, UIA_CheckBoxControlTypeId, UIA_RadioButtonControlTypeId,
                    UIA_HyperlinkControlTypeId, UIA_ListItemControlTypeId, UIA_TreeItemControlTypeId,
                    UIA_DataItemControlTypeId, UIA_TabItemControlTypeId, UIA_MenuItemControlTypeId,
                    UIA_TextControlTypeId, UIA_ImageControlTypeId].contains(&self.role) { return None }
                let offset = |end: i32, start: i32| (f64::from(end) - f64::from(start)) / anchor.scale_factor;
                Some(SurfaceRect {
                    x: anchor.bounds.x + offset(self.rect.left, origin.0),
                    y: anchor.bounds.y + offset(self.rect.top, origin.1),
                    width: offset(self.rect.right, self.rect.left), height: offset(self.rect.bottom, self.rect.top),
                })
            }
        }

        pub(super) fn clicks(driver: &mut WinSurfaceDriver<'_>, point: Point, double: bool) -> Result<(), SurfaceError> {
            use crate::screen::attended_visual::frame_gate::FrameGate;
            let at = driver.pixel(point)?;
            let anchor = driver.anchor.clone().ok_or(WindowGone)?;
            let (_apartment, client) = client()?;
            let node = resolve(driver, &client, Some(at))?;
            let target = Target::read(&node)?;
            let control = target.control(&anchor, driver.origin);
            driver.move_to(at, false)?;
            FrameGate::taps(double, |_, hover| {
                driver.check(at, false, true)?;
                FrameGate::click_sample(&anchor, point, control, hover, || driver.recheck())?;
                let fresh = resolve(driver, &client, Some(at))?;
                // SAFETY: compare live elements in the same apartment before each down.
                if !unsafe { client.CompareElements(&node, &fresh) }.is_ok_and(|v| v.as_bool())
                    || Target::read(&fresh)? != target { return Err(ViewChanged) }
                driver.tap(at)
            })
        }

        pub(super) fn press(driver: &WinSurfaceDriver<'_>, at: Pixel) -> Result<Press, SurfaceError> {
            let (_apartment, client) = client()?;
            let node = resolve(driver, &client, Some(at))?;
            // SAFETY: the provider must explicitly report no Invoke pattern.
            // Failure to obtain or call an advertised pattern never falls through.
            unsafe {
                let recheck = || {
                    let fresh = resolve(driver, &client, Some(at))?;
                    if !client.CompareElements(&fresh, &node).is_ok_and(|v| v.as_bool()) { return Err(ViewChanged) }
                    driver.check(at, false, false)
                };
                let has = |property| {
                    let flag = node.GetCurrentPropertyValue(property).map_err(|_| DriverUnavailable)?;
                    bool::try_from(&flag).map_err(|_| DriverUnavailable)
                };
                if has(UIA_IsInvokePatternAvailablePropertyId)? {
                    let invoke: IUIAutomationInvokePattern = node.GetCurrentPatternAs(UIA_InvokePatternId).map_err(|_| DriverUnavailable)?;
                    recheck()?;
                    invoke.Invoke().map_err(|_| DispatchUncertain)?;
                } else if has(UIA_IsTogglePatternAvailablePropertyId)? {
                    let toggle: IUIAutomationTogglePattern = node.GetCurrentPatternAs(UIA_TogglePatternId).map_err(|_| DriverUnavailable)?;
                    let before = toggle.CurrentToggleState().map_err(|_| DriverUnavailable)?;
                    recheck()?;
                    if toggle.CurrentToggleState().ok() != Some(before) { return Err(ViewChanged) }
                    toggle.Toggle().map_err(|_| DispatchUncertain)?;
                } else { return Ok(Press::Unsupported) }
                Ok(Press::Sent)
            }
        }

        fn selection(node: &IUIAutomationElement) -> windows::core::Result<(String, String, String)> {
            // SAFETY: the ranges belong to this field, not the global selection.
            unsafe {
                let text: IUIAutomationTextPattern = node.GetCurrentPatternAs(UIA_TextPatternId)?;
                let selected = text.GetSelection()?;
                if selected.Length()? != 1 { return Err(windows::core::Error::from(windows::Win32::Foundation::E_FAIL)) }
                let r = selected.GetElement(0)?;
                let left = text.DocumentRange()?;
                let right = text.DocumentRange()?;
                left.MoveEndpointByRange(TextPatternRangeEndpoint_End, &r, TextPatternRangeEndpoint_Start)?;
                right.MoveEndpointByRange(TextPatternRangeEndpoint_Start, &r, TextPatternRangeEndpoint_End)?;
                Ok((left.GetText(4097)?.to_string(), r.GetText(4097)?.to_string(), right.GetText(4097)?.to_string()))
            }
        }

        pub(super) fn insert(driver: &WinSurfaceDriver<'_>, text: &str)
            -> Result<(), SurfaceError>
        {
            let (_apartment, client) = client()?;
            let node = resolve(driver, &client, None)?;
            // SAFETY: use only the verified focused edit and its own private
            // value. No selection, value or text is copied to the receipt.
            unsafe {
                if node.CurrentControlType().ok() != Some(UIA_EditControlTypeId) { return Err(InvalidKeyboard) }
                let value: IUIAutomationValuePattern = node.GetCurrentPatternAs(UIA_ValuePatternId).map_err(|_| InvalidKeyboard)?;
                if !value.CurrentIsReadOnly().is_ok_and(|v| !v.as_bool()) { return Err(InvalidKeyboard) }
                let old = selection(&node).map_err(|_| InvalidKeyboard)?;
                let original = format!("{}{}{}", old.0, old.1, old.2);
                if original.len() > 4096 || value.CurrentValue().map_err(|_| InvalidKeyboard)?.to_string() != original {
                    return Err(InvalidKeyboard)
                }
                let expected = format!("{}{}{}", old.0, text, old.2);
                let current = || resolve(driver, &client, None).is_ok_and(|fresh|
                    client.CompareElements(&node, &fresh).is_ok_and(|v| v.as_bool()));
                if !current() || selection(&node).ok().as_ref() != Some(&old) { return Err(ViewChanged) }
                driver.keyboard_ready()?;
                if old.0.is_empty() && old.2.is_empty() {
                    value.SetValue(&windows::core::BSTR::from(text)).map_err(|_| DispatchUncertain)?;
                } else {
                    // ValuePattern replaces the entire value. It cannot insert
                    // at a partial selection, so leave surrounding text intact.
                    let ready = || {
                        let fresh = resolve(driver, &client, None)?;
                        if !client.CompareElements(&node, &fresh).is_ok_and(|v| v.as_bool())
                            || !value.CurrentIsReadOnly().is_ok_and(|v| !v.as_bool()) { return Err(ViewChanged) }
                        // This also checks every physical key, including modifier-only transitions.
                        driver.keyboard_ready()
                    };
                    if let Err((error, completed, partial)) = unicode_chunks(text, ready, |c| {
                        let mut accepted = 0;
                        batch(&unicode(c), |events| { accepted = submit(events); accepted }, single).map_err(|_| accepted)
                    }) {
                        if completed == 0 && partial == 0 { return Err(error) }
                        eprintln!("cursio: Unicode input stopped after {completed} scalars and {partial} additional events");
                        return Err(DispatchUncertain)
                    }
                }
                for attempt in 0..2 {
                    if attempt != 0 { std::thread::sleep(Duration::from_millis(80)); }
                    if current() && value.CurrentValue().is_ok_and(|v| v.to_string() == expected)
                        && selection(&node).is_ok_and(|(_, selected, _)| selected.is_empty()) { return Ok(()) }
                }
            }
            Err(DispatchUncertain)
        }
    }

    impl SurfaceDriver for WinSurfaceDriver<'_> {
        fn observe(&mut self) -> Result<LiveSurface, SurfaceError> {
            self.anchor = None;
            let live = (self.sample)(false)?;
            self.anchor = live.current.clone();
            Ok(live)
        }

        fn observe_after_step(&mut self) -> Result<LiveSurface, SurfaceError> {
            self.anchor = None;
            let live = (self.sample)(true)?;
            self.anchor = live.current.clone();
            Ok(live)
        }

        fn takeover(&mut self) -> bool { self.busy(false) }

        fn type_text(&mut self, text: &str) -> Result<(), SurfaceError> {
            check_text(text)?;
            access::insert(self, text)
        }

        fn press_key(&mut self, key: &str, modifiers: &[String]) -> Result<(), SurfaceError> {
            let events = chord(key, modifiers)?;
            self.keyboard_ready()?;
            batch(&events, submit, single)
        }

        fn hover(&mut self, at: Point) -> Result<(), SurfaceError> {
            let at = self.pixel(at)?;
            self.check(at, false, false)?;
            let mut here = POINT::default();
            // SAFETY: the output is a writable POINT in physical virtual-desktop pixels.
            unsafe { GetPhysicalCursorPos(&mut here).map_err(|_| SurfaceError::DriverUnavailable)?; }
            let anchor = self.anchor.as_ref().ok_or(SurfaceError::WindowGone)?;
            let inside = |pixel: i32, origin: i32, extent: f64| {
                let last = (extent * anchor.scale_factor).round().max(1.0) as i32 - 1;
                pixel.clamp(origin, origin.saturating_add(last))
            };
            let start = (inside(here.x, self.origin.0, anchor.bounds.width), inside(here.y, self.origin.1, anchor.bounds.height));
            glide(drag_points(start, at, 12).skip(1), |point| self.move_to(point, false))?;
            self.check(at, false, true)
        }

        fn native_press(&mut self, at: Point) -> Result<crate::screen::attended_visual::delivery::Press, SurfaceError> {
            access::press(self, self.pixel(at)?)
        }

        fn click(&mut self, at: Point) -> Result<(), SurfaceError> {
            access::clicks(self, at, false)
        }

        fn double_click(&mut self, at: Point) -> Result<(), SurfaceError> {
            access::clicks(self, at, true)
        }

        fn drag(&mut self, from: Point, to: Point) -> Result<(), SurfaceError> {
            let (start, end) = (self.pixel(from)?, self.pixel(to)?);
            self.check(end, false, false)?;
            to_absolute_input(self.layout, end.0, end.1)?;
            self.move_to(start, false)?;
            self.recheck()?;
            self.check(end, false, false)?;
            self.check(start, false, true)?;
            let mut held = press()?;
            for next in drag_points(start, end, 24).skip(1) {
                std::thread::sleep(Duration::from_millis(8));
                self.move_to(next, true)?;
            }
            self.check(end, true, true)?;
            held.finish()
        }

        fn scroll(&mut self, at: Point, delta_y: i32) -> Result<(), SurfaceError> {
            if delta_y == 0 || !(-200..=200).contains(&delta_y) { return Err(SurfaceError::InvalidScroll); }
            let at = self.pixel(at)?;
            self.move_to(at, false)?;
            self.recheck()?;
            self.check(at, false, true)?;
            send(MOUSEEVENTF_WHEEL, (0, 0), wheel_data(delta_y) as u32)
        }
    }

    #[cfg(test)]
    mod keyboard_tests {
        use super::*;
        use std::cell::RefCell;

        thread_local! { static RELEASED: RefCell<Vec<(u16, u16)>> = const { RefCell::new(Vec::new()) }; }

        fn record(event: &INPUT) -> Result<(), SurfaceError> {
            assert_eq!(event.r#type, INPUT_KEYBOARD);
            // SAFETY: the discriminator above identifies a keyboard event.
            let key = unsafe { event.Anonymous.ki };
            assert!(key.dwFlags.contains(KEYEVENTF_KEYUP));
            assert_eq!(key.dwExtraInfo, OWN_INPUT_EXTRA_INFO);
            RELEASED.with_borrow_mut(|v| v.push((key.wVk.0, key.wScan)));
            Ok(())
        }

        #[test]
        fn partial_chord_releases_only_outstanding_keys_in_reverse_order() {
            let events = chord("a", &["ctrl".into(), "shift".into()]).unwrap();
            assert!(batch(&events, |_| 4, record).is_err());
            assert_eq!(RELEASED.take(), [(VK_SHIFT.0, 0), (VK_CONTROL.0, 0)]);
            assert!(batch(&events, |_| 0, record).is_err());
            assert!(batch(&events, |e| e.len(), record).is_ok());
            assert!(RELEASED.take().is_empty());
            for key in crate::screen::attended_visual::plan::NAMED_KEYS { assert!(virtual_key(key).is_some()); }
            assert_eq!(virtual_key("a"), Some(VK_A));
            assert_eq!(virtual_key("f12"), Some(VK_F12));
        }

        #[test]
        fn unicode_settles_each_surrogate_independently() {
            let events = unicode('𐐷');
            assert_eq!(events.len(), 4);
            for (i, event) in events.iter().enumerate() {
                assert_eq!(event.r#type, INPUT_KEYBOARD);
                // SAFETY: the discriminator above identifies a keyboard event.
                let key = unsafe { event.Anonymous.ki };
                assert_eq!(key.dwExtraInfo, OWN_INPUT_EXTRA_INFO);
                assert_eq!(key.wScan, [0xd801, 0xdc37][i / 2]);
                assert!(key.dwFlags.contains(KEYEVENTF_UNICODE));
                assert_eq!(key.dwFlags.contains(KEYEVENTF_KEYUP), i % 2 == 1);
            }
            assert!(batch(&events, |_| 3, record).is_err());
            assert_eq!(RELEASED.take(), [(0, 0xdc37)]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: VirtualDesktop = VirtualDesktop { origin_x: 0, origin_y: 0, width: 1920, height: 1080 };

    #[test]
    fn both_corners_and_every_column_round_trip() {
        assert_eq!(to_absolute_input(SCREEN, 0, 0), Ok((0, 0)));
        assert_eq!(to_absolute_input(SCREEN, 1919, 1079), Ok((65535, 65535)));
        for width in [1, 2, 1920, 3840, 65535, 65536] {
            for x in 0..width {
                let (dx, dy) = to_absolute_input(VirtualDesktop { width, ..SCREEN }, x, 540).unwrap();
                assert_eq!(i64::from(dx) * i64::from(width) / 65536, i64::from(x));
                assert_eq!(dy * SCREEN.height / 65536, 540);
            }
        }
    }

    #[test]
    fn secondary_displays_left_and_above_share_the_virtual_origin() {
        let d = VirtualDesktop { origin_x: -2560, origin_y: -1440, width: 4480, height: 2520 };
        assert_eq!(to_absolute_input(d, -2560, -1440), Ok((0, 0)));
        assert_eq!(to_absolute_input(d, 1919, 1079), Ok((65535, 65535)));
        for (x, y) in [(-1, -1), (0, 0), (12, -32), (-100, 400)] {
            let (dx, dy) = to_absolute_input(d, x, y).unwrap();
            assert_eq!(dx * d.width / 65536 + d.origin_x, x);
            assert_eq!(dy * d.height / 65536 + d.origin_y, y);
        }
    }

    #[test]
    fn physical_window_and_hover_target_round_trip_at_high_dpi() {
        let bounds = window_points(SurfaceRect { x: -1600., y: 120., width: 900., height: 600. }, 1.5);
        let anchor = SurfaceAnchor {
            window_id: 1, generation: "g".into(), display_id: 2, frame_sha256: "a".repeat(64), scale_factor: 1.5, bounds,
        };
        let point = bounds.point(super::super::plan::NormPoint { u: 0.25, v: 0.75 }).unwrap();
        assert_eq!(physical(&anchor, (-1600, 120), point), Ok((-1375, 570)));
    }

    #[test]
    fn high_dpi_scales_only_the_window_local_distance() {
        let anchor = SurfaceAnchor {
            window_id: 1, generation: "g".into(), display_id: 2, frame_sha256: "a".repeat(64), scale_factor: 1.5,
            bounds: SurfaceRect { x: -800.0, y: 80.0, width: 600.0, height: 400.0 },
        };
        let origin = (-1600, 120);
        let (x, y) = physical(&anchor, origin, (-599.0, 180.0)).unwrap();
        assert_eq!((x, y), (-1298, 270));
        let d = VirtualDesktop { origin_x: -1920, width: 3840, ..SCREEN };
        let (dx, dy) = to_absolute_input(d, x, y).unwrap();
        assert_eq!((dx * d.width / 65536 - 1920, dy * d.height / 65536), (x, y));
        for pt in [(f64::NAN, 90.0), (-801.0, 90.0), (-500.0, 481.0)] {
            assert_eq!(physical(&anchor, origin, pt), Err(SurfaceError::InvalidPoint));
        }
    }

    #[test]
    fn refuses_bad_extents_outside_pixels_and_unrepresentable_coordinates() {
        for (width, height) in [(0, 1), (1, 0), (-1, 1), (1, -1)] {
            assert_eq!(to_absolute_input(VirtualDesktop { width, height, ..SCREEN }, 0, 0), Err(SurfaceError::InvalidBounds));
        }
        let d = VirtualDesktop { origin_x: -100, origin_y: -50, ..SCREEN };
        for (x, y) in [(-101, 0), (1820, 0), (0, -51), (0, 1030), (i32::MAX, i32::MIN)] {
            assert_eq!(to_absolute_input(d, x, y), Err(SurfaceError::InvalidPoint));
        }
        let huge = VirtualDesktop { width: 131072, ..SCREEN };
        assert_eq!(to_absolute_input(huge, 1, 0), Err(SurfaceError::InvalidPoint));
    }

    #[test]
    fn drag_eases_in_and_out_in_both_directions() {
        let (a, b) = ((-500, 300), (500, -700));
        let points: Vec<_> = drag_points(a, b, 10).collect();
        assert_eq!((points[0], points[5], points[10]), (a, (0, -200), b));
        assert!(points.windows(2).all(|p| p[0].0 < p[1].0 && p[0].1 > p[1].1));
        let middle = points[5].0 - points[4].0;
        assert!(points[1].0 - a.0 < middle && b.0 - points[9].0 < middle);
        assert_eq!(drag_points(b, a, 0).collect::<Vec<_>>(), [b, a]);
        assert!(drag_points(a, a, 3).all(|p| p == a));
    }
}

/// A picker image has no desktop source DC. Print only into our private
/// top-down DIB, and discard it if the ticket or physical bounds changed.
#[cfg(all(windows, feature = "windows-automation", not(any(test, test_support))))]
pub(in crate::screen) fn thumbnail(hwnd: u64, current: impl Fn() -> bool) -> Option<Vec<u8>> {
    use windows::Win32::{
        Foundation::{HWND, RECT},
        Graphics::Gdi::*,
        UI::{HiDpi::*, WindowsAndMessaging::GetWindowRect},
    };
    #[link(name = "user32")]
    unsafe extern "system" {
        fn PrintWindow(hwnd: HWND, dc: HDC, flags: u32) -> i32;
    }
    const PW_RENDERFULLCONTENT: u32 = 2;

    #[derive(Default)]
    struct Dib {
        dpi: DPI_AWARENESS_CONTEXT,
        dc: HDC,
        bitmap: HBITMAP,
        previous: HGDIOBJ,
    }
    impl Drop for Dib {
        fn drop(&mut self) {
            // SAFETY: deselect before deleting, including after any early return.
            unsafe {
                if !self.previous.is_invalid() { SelectObject(self.dc, self.previous); }
                if !self.dc.is_invalid() { let _ = DeleteDC(self.dc); }
                if !self.bitmap.is_invalid() { let _ = DeleteObject(HGDIOBJ(self.bitmap.0)); }
                if !self.dpi.0.is_null() { SetThreadDpiAwarenessContext(self.dpi); }
            }
        }
    }

    let hwnd = HWND(usize::try_from(hwnd).ok()? as *mut _);
    if hwnd.0.is_null() { return None }
    let mut bounds = RECT::default();
    // SAFETY: the owned bitmap is selected into a worker-local memory DC.
    // Width, stride and height are bounded before accessing the DIB.
    unsafe {
        let mut dib = Dib { dpi: SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2), ..Default::default() };
        if dib.dpi.0.is_null() { return None }
        GetWindowRect(hwnd, &mut bounds).ok()?;
        let w = bounds.right.checked_sub(bounds.left)?;
        let h = bounds.bottom.checked_sub(bounds.top)?;
        if w <= 0 || h <= 0 || i64::from(w) * i64::from(h) > 32 * 1024 * 1024 { return None }
        dib.dc = CreateCompatibleDC(None);
        if dib.dc.is_invalid() { return None }
        let mut info = BITMAPINFO::default();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h,
            biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        dib.bitmap = CreateDIBSection(Some(dib.dc), &info, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        if bits.is_null() { return None }
        dib.previous = SelectObject(dib.dc, HGDIOBJ(dib.bitmap.0));
        if dib.previous.is_invalid() { return None }
        let (w, h) = (w as usize, h as usize);
        bits.cast::<u8>().write_bytes(0, w * h * 4);
        if !current() || PrintWindow(hwnd, dib.dc, PW_RENDERFULLCONTENT) == 0 || !GdiFlush().as_bool() || !current() {
            return None;
        }
        let mut after = RECT::default();
        GetWindowRect(hwnd, &mut after).ok()?;
        if after != bounds { return None }
        let pixels = std::slice::from_raw_parts(bits.cast::<u8>(), w * h * 4);
        let scale = (336.0 / w as f64).min(210.0 / h as f64).min(1.0);
        let width = ((w as f64 * scale).round() as usize).max(1);
        let height = ((h as f64 * scale).round() as usize).max(1);
        let mut rgb = Vec::with_capacity(width * height * 3);
        for y in 0..height {
            for x in 0..width {
                let at = ((y * h / height) * w + x * w / width) * 4;
                rgb.extend_from_slice(&[pixels[at + 2], pixels[at + 1], pixels[at]]);
            }
        }
        if rgb.iter().all(|&byte| byte == 0) { return None }
        crate::term_images::encode_uncompressed_png(width as u32, height as u32, 2, &rgb)
    }
}
