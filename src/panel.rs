//! The rail's windows: panels at the edge of the screen, which float over
//! the other apps and take clicks without making Cursio the app in front.
//!
//! GPUI opens such a window (`PopUp`), and cannot move it afterwards. The
//! system can, so a panel is given its place by the system once it exists,
//! and glass is put behind what it shows, shape by shape, because the glass
//! is as round as the shapes are and the window is only a rectangle.

#[cfg(any(windows, test))]
mod win32;
#[cfg(windows)]
use windows::Win32::{Foundation::{HWND, RECT}, UI::{HiDpi::GetDpiForWindow, WindowsAndMessaging::{GetWindowRect, ShowWindow, SW_SHOWNOACTIVATE}}};
use crate::summon::Frame;
#[cfg(target_os = "macos")]
use crate::theme::Appearance;
use gpui_kit::{
    AnyWindowHandle, App, Bounds, Entity, Render, Result, Window, WindowBackgroundAppearance,
    WindowBounds, WindowDecorations, WindowKind, WindowOptions, point, px, size,
};

// What the screen of Windows says (`crate::windows`, whose arithmetic every system's tests run) is the four numbers of a frame, counted the same way.
#[cfg(any(windows, test))]
impl From<crate::windows::Area> for Frame {
    fn from(area: crate::windows::Area) -> Frame {
        Frame { x: area.x, y: area.y, w: area.w, h: area.h }
    }
}

/// A rounded rectangle that gets a blurred backdrop. Measured from the
/// window's top left corner, in points, as GPUI lays things out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub radius: f64,
}

impl Shape {
    pub fn mix(self, other: Shape, t: f64) -> Shape {
        let at = |a: f64, b: f64| a + (b - a) * t;
        Shape {
            x: at(self.x, other.x),
            y: at(self.y, other.y),
            w: at(self.w, other.w),
            h: at(self.h, other.h),
            radius: at(self.radius, other.radius),
        }
    }
}

/// How a panel looks at one moment: where it is, and the shapes in it. The rail's plate has no glass: it is drawn as a path, from the
/// `parts` that say where its column and its card are in the window.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub frame: Frame,
    pub shapes: Vec<Shape>,
    pub parts: Option<crate::rail::plate::Parts>,
}

impl Look {
    pub fn mix(&self, other: &Look, t: f64) -> Look {
        let at = |a: f64, b: f64| a + (b - a) * t;
        Look {
            frame: Frame {
                x: at(self.frame.x, other.frame.x),
                y: at(self.frame.y, other.frame.y),
                w: at(self.frame.w, other.frame.w),
                h: at(self.frame.h, other.frame.h),
            },
            // Shapes that appear or go are taken as they will be.
            shapes: if self.shapes.len() == other.shapes.len() {
                self.shapes.iter().zip(&other.shapes).map(|(a, b)| a.mix(*b, t)).collect()
            } else {
                other.shapes.clone()
            },
            // The same for the plate's parts. They are measured in the window, and the frame is mixed with the same `t`, so a part that is where
            // it was on the screen at both ends is there on the way.
            parts: match (self.parts, other.parts) {
                (Some(a), Some(b)) => Some(a.mix(b, t)),
                (_, other) => other,
            },
        }
    }
}

/// The looks between two, the last being the second, easing out so that a
/// panel arrives gently.
pub fn glide(from: &Look, to: &Look, steps: usize) -> Vec<Look> {
    let steps = steps.max(1);
    (1..=steps)
        .map(|step| {
            let t = step as f64 / steps as f64;
            from.mix(to, 1.0 - (1.0 - t).powi(3))
        })
        .collect()
}

/// The part of the screen the panels may take, and where the screen ends at
/// the top, when there is no screen to ask (a test).
pub const FALLBACK: (Frame, f64) = (Frame { x: 0.0, y: 0.0, w: 1440.0, h: 876.0 }, 900.0);

/// The free part of the main screen and its top, as the system says; a test
/// is told the same thing wherever it runs. On Windows the main screen is the
/// primary monitor, and its free part is what its taskbar leaves.
pub fn area(scripted: bool) -> (Frame, f64) {
    #[cfg(target_os = "macos")]
    if !scripted
        && let Some(area) = crate::macos::primary_area() {
            return area;
        }
    #[cfg(windows)]
    if !scripted
        && let Some((area, ceiling)) = crate::windows::primary_area()
    {
        return (area.into(), ceiling);
    }
    #[cfg(not(target_os = "macos"))]
    let _ = scripted;
    FALLBACK
}

/// The whole of the screen with the pointer (the menu bar and the Dock are on
/// it too), and how tall the main screen is: where something laid over all of
/// that screen goes. A test is told the same thing wherever it runs. On
/// Windows it is the whole of the primary monitor, the taskbar included: a
/// window opens there unless it is told another monitor, which it is not.
pub fn screen(scripted: bool) -> (Frame, f64) {
    #[cfg(target_os = "macos")]
    if !scripted
        && let Some(screen) = crate::macos::screen_at_pointer()
    {
        return screen;
    }
    #[cfg(windows)]
    if !scripted
        && let Some((screen, ceiling)) = crate::windows::primary_screen()
    {
        return (screen.into(), ceiling);
    }
    #[cfg(not(target_os = "macos"))]
    let _ = scripted;
    (Frame { x: 0.0, y: 0.0, w: 1440.0, h: 900.0 }, 900.0)
}

/// The pointer and the button of a mouse that a test says there are: where it
/// is, and whether the button is down. Nobody has a real one in a scripted run.
#[cfg(all(not(test), feature = "offscreen"))]
static PRETENDED: std::sync::Mutex<Option<((f64, f64), bool)>> = std::sync::Mutex::new(None);

#[cfg(all(test, feature = "offscreen"))]
std::thread_local! {
    static PRETENDED: std::cell::Cell<Option<((f64, f64), bool)>> = const { std::cell::Cell::new(None) };
}

#[cfg(feature = "offscreen")]
fn pretended() -> Option<((f64, f64), bool)> {
    #[cfg(not(test))]
    {
        use crate::unpoisoned::Locked as _;
        *PRETENDED.locked()
    }
    #[cfg(test)]
    {
        PRETENDED.with(std::cell::Cell::get)
    }
}

/// A test puts the pointer somewhere (`None` takes it away again).
#[cfg(feature = "offscreen")]
pub fn pretend_pointer(at: Option<((f64, f64), bool)>) {
    #[cfg(not(test))]
    {
        use crate::unpoisoned::Locked as _;
        *PRETENDED.locked() = at;
    }
    #[cfg(test)]
    {
        PRETENDED.with(|slot| slot.set(at));
    }
}

/// Whether a test has put a pointer somewhere.
pub fn pretending() -> bool {
    #[cfg(feature = "offscreen")]
    {
        pretended().is_some()
    }
    #[cfg(not(feature = "offscreen"))]
    {
        false
    }
}

/// Where the pointer is, in the same coordinates as the panels' frames (a test
/// has no pointer to ask).
pub fn pointer(scripted: bool) -> Option<(f64, f64)> {
    #[cfg(feature = "offscreen")]
    if let Some((at, _)) = pretended() {
        return Some(at);
    }
    #[cfg(target_os = "macos")]
    if !scripted {
        return crate::macos::pointer();
    }
    #[cfg(windows)]
    if !scripted {
        return crate::windows::pointer();
    }
    let _ = scripted;
    None
}

/// Whether the left button of the mouse is held down (a test has no mouse).
pub fn button_down(scripted: bool) -> bool {
    #[cfg(feature = "offscreen")]
    if let Some((_, down)) = pretended() {
        return down;
    }
    #[cfg(target_os = "macos")]
    if !scripted {
        return crate::macos::left_button_down();
    }
    let _ = scripted;
    false
}

/// Options for a borderless, transparent window that floats above other apps
/// without activating this one. `focus` says whether it takes the keyboard
/// as it opens.
pub fn options(frame: Frame, ceiling: f64, focus: bool) -> WindowOptions {
    let bounds = Bounds::new(
        point(px(frame.x as f32), px((ceiling - frame.y - frame.h) as f32)),
        size(px(frame.w as f32), px(frame.h as f32)),
    );
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: None,
        focus,
        show: true,
        kind: WindowKind::PopUp,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        app_id: Some("cursio".into()),
        window_decorations: Some(WindowDecorations::Server),
        ..Default::default()
    }
}

/// Opens a panel, with glass behind its shapes where the system has it.
#[cfg_attr(not(target_os = "macos"), allow(unused_variables))]
pub fn open<V: Render>(
    options: WindowOptions,
    shapes: &[Shape],
    dark: bool,
    cx: &mut App,
    build: impl FnOnce(&mut Window, &mut App) -> Entity<V>,
) -> Result<(AnyWindowHandle, Entity<V>)> {
    #[cfg(target_os = "macos")]
    let appearance = if dark { Appearance::Dark } else { Appearance::Light };
    // Switching to a shared window also opens the automatic rail. Its first frame is hidden
    // until the slide starts. Finish its borderless style outside the GPUI update, just like
    // the share strip, so AppKit can deliver a synchronous resize during the handoff.
    #[cfg(target_os = "macos")]
    if !options.focus {
        let opened = crate::theme::open_window(options, cx, build)?;
        let shapes = shapes.to_vec();
        after_panel_open(opened.0, cx, crate::macos::panel_view, move |view| {
            crate::macos::prepare_panel_with(&view, &shapes, appearance, &crate::macos::rail_plan());
        });
        return Ok(opened);
    }
    crate::theme::open_window(options, cx, move |window, cx| {
        #[cfg(target_os = "macos")]
        if let Some(view) = crate::macos::panel_view(window) {
            crate::macos::prepare_panel_with(&view, shapes, appearance, &crate::macos::rail_plan());
        }
        // What the system draws round the window (a line, rounded corners, a shadow) is the window's, and a panel's window is larger than the plate it holds: the window's log says what the
        // system has made of it, and `CURSIO_POPUP_FRAME` can take that off for a look (`backdrop::dress_popup`).
        #[cfg(windows)]
        crate::backdrop::dress_popup(window, dark, cx);
        build(window, cx)
    })
}

/// Opens the quick terminal's panel: a panel as `open` makes it, with the plan of its own (`railplan::quick_plan`) and, while `out_of_sharing`, left out of what the system
/// shares of the screen.
#[cfg_attr(not(target_os = "macos"), allow(unused_variables))]
pub fn open_quick<V: Render>(
    options: WindowOptions,
    shapes: &[Shape],
    dark: bool,
    out_of_sharing: bool,
    cx: &mut App,
    build: impl FnOnce(&mut Window, &mut App) -> Entity<V>,
) -> Result<(AnyWindowHandle, Entity<V>)> {
    let shapes = shapes.to_vec();
    crate::theme::open_window(options, cx, move |window, cx| {
        #[cfg(target_os = "macos")]
        crate::macos::prepare_quick_panel(
            window,
            &shapes,
            if dark { Appearance::Dark } else { Appearance::Light },
            out_of_sharing,
        );
        build(window, cx)
    })
}

/// Keep the share strip and the marks private from the first draw. On macOS both the
/// style mask and the frame can call GPUI's resize handler immediately. A deferred app
/// update still holds the app borrow, so finish the native work outside the update.
#[cfg_attr(not(target_os = "macos"), allow(unused_variables))]
pub fn open_share<V: Render>(
    options: WindowOptions,
    appearance: crate::theme::Appearance,
    frame: Frame,
    through: bool,
    cx: &mut App,
    build: impl FnOnce(&mut Window, &mut App) -> Entity<V>,
) -> Result<(AnyWindowHandle, Entity<V>)> {
    open_private(options, appearance, frame, through, false, cx, build)
}

/// The call controls take pointer presses without taking the foreground app's keyboard.
pub(crate) fn open_voice<V: Render>(
    width: f32, height: f32, appearance: crate::theme::Appearance, cx: &mut App,
    build: impl FnOnce(&mut Window, &mut App) -> Entity<V>,
) -> Result<(AnyWindowHandle, Entity<V>)> {
    let (free, ceiling) = area(crate::flavour::scripted());
    let w = f64::from(crate::scale::lens(width));
    let h = f64::from(crate::scale::lens(height));
    let frame = Frame { x: free.x + (free.w - w) / 2.0, y: free.y + 24.0, w, h };
    open_private(options(frame, ceiling, false), appearance, frame, false, true, cx, build)
}

#[cfg_attr(not(target_os = "macos"), allow(unused_variables))]
fn open_private<V: Render>(
    options: WindowOptions, appearance: crate::theme::Appearance, frame: Frame, through: bool, voice: bool,
    cx: &mut App, build: impl FnOnce(&mut Window, &mut App) -> Entity<V>,
) -> Result<(AnyWindowHandle, Entity<V>)> {
    #[cfg(windows)]
    let options = WindowOptions { show: false, ..options };
    let opened = crate::theme::open_window(options, cx, move |window, cx| {
        #[cfg(not(windows))]
        if let Some(native) = Native::of(window) {
            native.set_sharing(true);
            if through {
                native.click_through(true);
            }
        }
        build(window, cx)
    })?;
    #[cfg(windows)]
    opened.0.update(cx, |_, window, _| -> std::io::Result<()> {
        if crate::flavour::scripted() { return Ok(()); }
        let Some(native) = Native::of(window) else {
            window.remove_window();
            return Err(std::io::ErrorKind::Unsupported.into());
        };
        if !native.set_sharing(true) || (through && !native.click_through(true))
            || (!through && !native.float_without_focus()) || (!through && !voice && !win32::install_strip(native.hwnd)) {
            window.remove_window();
            return Err(std::io::ErrorKind::PermissionDenied.into());
        }
        // SAFETY: this update owns the live panel and shows it without taking focus.
        unsafe { let _ = ShowWindow(native.hwnd, SW_SHOWNOACTIVATE); }
        Ok(())
    })??;
    #[cfg(target_os = "macos")]
    if voice {
        after_panel_open(opened.0, cx, |window| Some((Native::of(window)?, crate::macos::panel_view(window)?)), move |(native, view)| {
            let shape = Shape { x: 0.0, y: 0.0, w: frame.w, h: frame.h, radius: frame.h / 2.0 };
            let mut plan = crate::macos::quick_plan();
            plan.level = crate::railplan::LEVEL;
            crate::macos::prepare_panel_with(&view, &[shape], appearance, &plan);
            native.set_sharing(true);
            crate::macos::reshape_panel(&native.window, frame, &[shape]);
        });
    } else {
        after_panel_open(opened.0, cx, Native::of, move |native| {
            crate::macos::finish_share_panel(&native.window, appearance, frame, through);
        });
    }
    Ok(opened)
}

#[cfg(any(target_os = "macos", all(test, feature = "offscreen")))]
fn after_panel_open<T: 'static>(handle: AnyWindowHandle, cx: &App, read: fn(&Window) -> Option<T>, finish: impl FnOnce(T) + 'static) {
    cx.spawn(async move |cx| {
        // Stop may already have removed this panel. Resolve it only while it is still live.
        let Ok(Some(panel)) = handle.update(cx, |_, window, _| read(window)) else { return };
        finish(panel);
    })
    .detach();
}

/// A panel's system window, to be moved from between two updates of the app
/// (see `macos::native` for why).
pub struct Native {
    #[cfg(windows)]
    hwnd: HWND,
    #[cfg(target_os = "macos")]
    window: objc2::rc::Retained<objc2_app_kit::NSWindow>,
}

impl Native {
    #[cfg(all(windows, not(test)))]
    pub(crate) fn focus_strip(&self) -> bool { win32::focus_strip(self.hwnd) }

    #[cfg(all(windows, not(test)))]
    pub(crate) fn accepts_strip_key(&self) -> bool { win32::accepts_strip_key(self.hwnd) }

    #[cfg(all(windows, not(test)))]
    pub(crate) fn return_keyboard(&self, target: crate::screen::attended_win::platform::FocusReturn) {
        target.restore(self.hwnd.0 as u64);
    }

    #[cfg(windows)]
    fn float_without_focus(&self) -> bool {
        use windows::Win32::UI::WindowsAndMessaging::{
            GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos, GWL_EXSTYLE, HWND_TOPMOST,
            SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
        };
        // SAFETY: this window is still hidden and owned by the opening update.
        unsafe {
            let flags = (WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW).0 as isize;
            let style = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE);
            SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, style | flags);
            GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE) & flags == flags
                && SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE).is_ok()
        }
    }

    /// Whether the system can move a panel once it is open (`show`), as it can on a Mac: where it cannot, a panel is opened where it is to stay,
    /// for it would stay at the edge it was to slide in from, partly past the screen.
    pub const fn moves_panels() -> bool {
        cfg!(any(target_os = "macos", windows))
    }

    pub fn of(window: &Window) -> Option<Native> {
        #[cfg(target_os = "macos")]
        {
            crate::macos::native(window).map(|window| Native { window })
        }
        #[cfg(windows)]
        {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            let RawWindowHandle::Win32(handle) = HasWindowHandle::window_handle(window).ok()?.as_raw() else { return None };
            Some(Native { hwnd: HWND(handle.hwnd.get() as *mut _) })
        }
        #[cfg(not(any(target_os = "macos", windows)))]
        {
            let _ = window;
            None
        }
    }

    /// Puts the panel where `look` says, glass and all.
    pub fn show(&self, look: &Look) {
        #[cfg(target_os = "macos")]
        crate::macos::reshape_panel(&self.window, look.frame, &look.shapes);
        #[cfg(windows)]
        if let Some((_, ceiling)) = crate::windows::primary_screen() {
            let f = look.frame;
            let scale = self.scale();
            let _ = win32::move_panel(self.hwnd, f.x * scale, (ceiling - f.y - f.h) * scale, f.w * scale, f.h * scale);
        }
        #[cfg(not(any(target_os = "macos", windows)))]
        let _ = look;
    }

    /// How see-through the whole panel is: 0 is not there at all.
    pub fn fade(&self, alpha: f64) {
        #[cfg(target_os = "macos")]
        crate::macos::fade(&self.window, alpha);
        #[cfg(not(target_os = "macos"))]
        let _ = alpha;
    }

    pub fn tint(&self, dark: bool) {
        #[cfg(target_os = "macos")]
        crate::macos::retint_panel(&self.window, if dark { Appearance::Dark } else { Appearance::Light });
        #[cfg(not(target_os = "macos"))]
        let _ = dark;
    }

    /// The panel is left out of what the system shares of the screen (a screen share, a recording, a screenshot), or put back in.
    pub fn set_sharing(&self, out_of_sharing: bool) -> bool {
        #[cfg(target_os = "macos")]
        crate::macos::set_sharing(&self.window, out_of_sharing);
        #[cfg(windows)]
        { win32::set_capture_excluded(self.hwnd, out_of_sharing).is_ok() }
        #[cfg(not(windows))]
        { let _ = out_of_sharing; true }
    }

    /// The panel takes no press and no move of the pointer: they go to what is under it. What is drawn over another app's window to point at something in it is so.
    pub fn click_through(&self, through: bool) -> bool {
        #[cfg(target_os = "macos")]
        crate::macos::click_through(&self.window, through);
        #[cfg(windows)]
        { win32::set_click_through(self.hwnd, through).is_ok() }
        #[cfg(not(windows))]
        { let _ = through; true }
    }

    #[cfg(windows)]
    fn scale(&self) -> f64 {
        // SAFETY: the DPI query takes only the panel handle.
        crate::windows::pixels_per_point(unsafe { GetDpiForWindow(self.hwnd) })
    }

    /// Where the panel is now, in the system's coordinates: a panel that the person moves is the system's to move, and this is where it was left.
    pub fn frame(&self) -> Option<Frame> {
        #[cfg(target_os = "macos")]
        {
            Some(crate::macos::native_frame(&self.window))
        }
        #[cfg(windows)]
        {
            let (_, ceiling) = crate::windows::primary_screen()?;
            let mut r = RECT::default();
            // SAFETY: the output is a writable rectangle for this call.
            unsafe { GetWindowRect(self.hwnd, &mut r) }.ok()?;
            let scale = self.scale();
            Some(Frame { x: f64::from(r.left) / scale, y: ceiling - f64::from(r.bottom) / scale,
                w: f64::from(r.right - r.left) / scale, h: f64::from(r.bottom - r.top) / scale })
        }
        #[cfg(not(any(target_os = "macos", windows)))]
        {
            None
        }
    }

    /// What the panel asks of the system (which Spaces, how high) is asked again, as when `rail_everywhere` was changed.
    pub fn apply_plan(&self) {
        #[cfg(target_os = "macos")]
        crate::macos::apply_plan(&self.window, &crate::macos::rail_plan());
    }

    /// What the system has of the panel, for `cursio rail status`.
    pub fn facts(&self, which: &str) -> Option<crate::railstatus::PanelFacts> {
        #[cfg(target_os = "macos")]
        {
            Some(crate::macos::panel_facts(&self.window, which))
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = which;
            None
        }
    }

    /// The panel is going: what was kept for it is let go.
    pub fn forget(&self) {
        #[cfg(target_os = "macos")]
        crate::macos::forget_panel(&self.window);
    }

    /// The number the system knows the panel's window by (for a test that
    /// looks at the real window; the offscreen one has none).
    #[cfg(not(feature = "offscreen"))]
    pub fn number(&self) -> Option<u32> {
        #[cfg(target_os = "macos")]
        {
            Some(self.window.windowNumber() as u32)
        }
        #[cfg(not(target_os = "macos"))]
        {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn a_share_panel_can_report_a_synchronous_resize_when_its_style_changes(cx: &mut gpui_kit::TestAppContext) {
        let handle: AnyWindowHandle = cx.add_window(|_, _| gpui_kit::Empty).into();
        let mut app = cx.to_async();
        let resized = std::rc::Rc::new(std::cell::Cell::new(false));
        let seen = resized.clone();
        cx.update(|cx| {
            after_panel_open(handle, cx, |window| Some(window.window_handle()), move |panel| {
                // AppKit calls GPUI back from setStyleMask, before the native call returns.
                panel.update(&mut app, |_, window, cx| window.bounds_changed(cx)).expect("the app borrow was released");
                seen.set(true);
            });
            assert!(!resized.get());
        });
        cx.run_until_parked();
        assert!(resized.get());
    }

    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn returning_to_the_app_before_panel_setup_does_not_style_the_closed_rail(cx: &mut gpui_kit::TestAppContext) {
        let handle: AnyWindowHandle = cx.add_window(|_, _| gpui_kit::Empty).into();
        cx.update(|cx| {
            after_panel_open(handle, cx, |_| Some(()), |_| panic!("a closed panel must not be styled"));
            handle.update(cx, |_, window, _| window.remove_window()).unwrap();
        });
        cx.run_until_parked();
    }

    fn look(x: f64, h: f64, radius: f64) -> Look {
        Look {
            frame: Frame { x, y: 100.0, w: 68.0, h },
            shapes: vec![Shape { x: 10.0, y: 10.0, w: 48.0, h: h - 20.0, radius }],
            parts: None,
        }
    }

    #[test]
    fn a_glide_ends_where_it_was_going_and_slows_down() {
        let (from, to) = (look(0.0, 100.0, 4.0), look(40.0, 300.0, 24.0));
        let steps = glide(&from, &to, 10);
        assert_eq!(steps.len(), 10);
        assert_eq!(steps[9], to);
        assert!(steps.windows(2).all(|pair| pair[1].frame.h >= pair[0].frame.h));
        // The first step goes furthest.
        let first = steps[0].frame.h - from.frame.h;
        let last = steps[9].frame.h - steps[8].frame.h;
        assert!(first > last * 4.0);
        // The glass follows the window.
        assert_eq!(steps[4].shapes[0].h, steps[4].frame.h - 20.0);
    }

    #[test]
    fn shapes_that_come_or_go_are_taken_as_they_will_be() {
        let from = look(0.0, 100.0, 4.0);
        let mut to = look(0.0, 100.0, 4.0);
        to.shapes.push(to.shapes[0]);
        assert_eq!(glide(&from, &to, 3)[0].shapes.len(), 2);
    }

    #[test]
    fn a_window_is_opened_where_the_frame_says_in_gpui_coordinates() {
        // 900 high screen: a window at the bottom of the screen in AppKit's
        // coordinates is at the bottom in GPUI's (y grows downwards).
        let options = options(Frame { x: 100.0, y: 0.0, w: 68.0, h: 200.0 }, 900.0, false);
        let Some(WindowBounds::Windowed(bounds)) = options.window_bounds else {
            panic!("a window");
        };
        assert_eq!(f32::from(bounds.origin.x), 100.0);
        assert_eq!(f32::from(bounds.origin.y), 700.0);
        assert_eq!(f32::from(bounds.size.height), 200.0);
        assert!(!options.focus);
    }

    #[test]
    fn a_test_is_told_the_same_screen_everywhere() {
        assert_eq!(area(true), FALLBACK);
    }

    #[cfg(feature = "offscreen")]
    #[test]
    fn pretend_pointer_is_isolated_per_test_thread() {
        std::thread::scope(|s| {
            let a = s.spawn(|| {
                for _ in 0..200 {
                    pretend_pointer(Some(((10.0, 20.0), true)));
                    assert_eq!(pointer(true), Some((10.0, 20.0)));
                    assert!(button_down(true));
                }
                pretend_pointer(None);
            });
            let b = s.spawn(|| {
                for _ in 0..200 {
                    pretend_pointer(Some(((30.0, 40.0), false)));
                    assert_eq!(pointer(true), Some((30.0, 40.0)));
                    assert!(!button_down(true));
                }
                pretend_pointer(None);
            });
            a.join().unwrap();
            b.join().unwrap();
        });
    }
}
