//! The screen of Windows for the rail (`build267`): the free part of the monitor with the taskbar, and where the pointer is, in the points that GPUI
//! lays windows out in and with y growing upwards, which is what `macos.rs` gives the same two in.
//!
//! The system speaks in pixels counted from the top left corner of the primary monitor (a monitor at its left has a negative x, one above it a negative
//! y), and each monitor is drawn at a scale of its own: 100, 125, 150 and 200 percent are 96, 120, 144 and 192 dots per inch. GPUI lays a window out in
//! the points of the monitor it opens on, a pixel divided by that monitor's scale (`gpui-pre-windows` 0.3.10, `display.rs`), and `panel::options` turns a
//! frame counted upwards into a place counted downwards from the top with the `ceiling` it is given. What is here is that arithmetic, on numbers, so that
//! every system's tests run it, those of the build with no windows too (it asks nothing of a window system: `panel` makes the `Frame` it counts in of an
//! `Area`); the calls that read the numbers are at the end, for Windows only, and do nothing else.
//!
//! A window opens on the primary monitor unless it is told another (`WindowOptions::display_id`, which `panel::options` does not say), and bounds that
//! are not on that monitor are dropped for a default place. So the rail and the other panels are counted on the primary monitor, as the Mac's are on its
//! main screen, and the pointer is counted on the same one wherever it is: on a monitor at the left of it, it is at a negative x, which is no place of
//! the rail's.

/// A rectangle in points with y counted upwards from the bottom of the monitor: the four numbers of a `summon::Frame`, which is what the panels are counted in
/// and is not built where there is no window (`panel` turns the one into the other).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// A rectangle in pixels as the system says it: the four edges, counted from the top left corner of the primary monitor, y downwards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    fn is_empty(&self) -> bool {
        self.right <= self.left || self.bottom <= self.top
    }
}

/// A monitor as the system tells of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Monitor {
    /// All of it, the taskbar included.
    pub whole: Rect,
    /// What windows may take: all of it but what a taskbar, at whichever edge, has.
    pub work: Rect,
    /// The dots per inch it is drawn at: 96 is 100 percent. A system that says none (0) is taken to say 96.
    pub dpi: u32,
}

/// How many pixels a point is on a monitor drawn at `dpi` dots per inch.
pub fn pixels_per_point(dpi: u32) -> f64 {
    if dpi == 0 { 1.0 } else { f64::from(dpi) / 96.0 }
}

/// The monitor's rectangle `rect` in its points, with y counted upwards from the bottom of the whole monitor. (The edges are whole numbers, and so is
/// their difference: it is divided by the scale once, so that 48 pixels at 125 percent are the 38.4 points that a test reads.)
fn frame_in(monitor: &Monitor, rect: Rect) -> Area {
    let scale = pixels_per_point(monitor.dpi);
    Area {
        x: f64::from(rect.left) / scale,
        y: (f64::from(monitor.whole.bottom) - f64::from(rect.bottom)) / scale,
        w: (f64::from(rect.right) - f64::from(rect.left)) / scale,
        h: (f64::from(rect.bottom) - f64::from(rect.top)) / scale,
    }
}

/// How high the top of the desktop (where GPUI counts from) is above the bottom of the monitor, in its points: what `panel::options` is given
/// to turn a frame counted upwards into a place counted downwards.
fn ceiling_of(monitor: &Monitor) -> f64 {
    f64::from(monitor.whole.bottom) / pixels_per_point(monitor.dpi)
}

/// The whole of the monitor and its ceiling, where something laid over all of it goes.
pub fn screen_of(monitor: &Monitor) -> (Area, f64) {
    (frame_in(monitor, monitor.whole), ceiling_of(monitor))
}

/// What of the monitor windows may take, and its ceiling. A monitor that gives no free part (a system that does not say) is free all over.
pub fn area_of(monitor: &Monitor) -> (Area, f64) {
    let free = if monitor.work.is_empty() { monitor.whole } else { monitor.work };
    (frame_in(monitor, free), ceiling_of(monitor))
}

/// Where the pointer, at the pixel `at`, is in the points of `monitor` counted upwards from its bottom: the same coordinates as its frames, wherever
/// the pointer is (on a monitor that lies at the left of this one it is at a negative x).
pub fn pointer_in(monitor: &Monitor, at: (i32, i32)) -> (f64, f64) {
    let scale = pixels_per_point(monitor.dpi);
    (f64::from(at.0) / scale, (f64::from(monitor.whole.bottom) - f64::from(at.1)) / scale)
}

/// The primary monitor's free part and its ceiling, as the system says it now.
#[cfg(windows)]
pub fn primary_area() -> Option<(Area, f64)> {
    Some(area_of(&system::primary()?))
}

/// The whole of the primary monitor, and its ceiling.
#[cfg(windows)]
pub fn primary_screen() -> Option<(Area, f64)> {
    Some(screen_of(&system::primary()?))
}

/// Where the pointer is, in the points of the primary monitor counted upwards from its bottom (the frames of the panels are on it).
#[cfg(windows)]
pub fn pointer() -> Option<(f64, f64)> {
    let primary = system::primary()?;
    Some(pointer_in(&primary, system::cursor()?))
}

/// What is asked of the system: three numbers of the primary monitor, and the pointer. Nothing is written, and nothing is kept.
#[cfg(windows)]
mod system {
    use super::{Monitor, Rect};

    /// `POINT`.
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Point {
        x: i32,
        y: i32,
    }

    /// `RECT`.
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Edges {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    /// `MONITORINFO`: `size` is its own size, which the call wants to be told.
    #[repr(C)]
    struct Info {
        size: u32,
        monitor: Edges,
        work: Edges,
        flags: u32,
    }

    /// `MONITOR_DEFAULTTOPRIMARY`: the monitor of the point (0, 0), which is the primary one's, when no monitor has the point.
    const DEFAULT_TO_PRIMARY: u32 = 1;
    /// `MDT_EFFECTIVE_DPI`: what the monitor is drawn at, the scale that GPUI uses for it too.
    const EFFECTIVE_DPI: i32 = 0;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetCursorPos(point: *mut Point) -> i32;
        fn MonitorFromPoint(point: Point, flags: u32) -> isize;
        fn GetMonitorInfoW(monitor: isize, info: *mut Info) -> i32;
    }

    #[link(name = "shcore")]
    unsafe extern "system" {
        fn GetDpiForMonitor(monitor: isize, kind: i32, x: *mut u32, y: *mut u32) -> i32;
    }

    fn rect_of(edges: Edges) -> Rect {
        Rect { left: edges.left, top: edges.top, right: edges.right, bottom: edges.bottom }
    }

    /// The primary monitor, or nothing when the system will not say.
    pub fn primary() -> Option<Monitor> {
        // SAFETY: the calls read the system's monitor table and write only into the values here, which are alive and the size that the calls are told (`size`).
        unsafe {
            let monitor = MonitorFromPoint(Point { x: 0, y: 0 }, DEFAULT_TO_PRIMARY);
            if monitor == 0 {
                return None;
            }
            let mut info = Info { size: size_of::<Info>() as u32, monitor: Edges { left: 0, top: 0, right: 0, bottom: 0 }, work: Edges { left: 0, top: 0, right: 0, bottom: 0 }, flags: 0 };
            if GetMonitorInfoW(monitor, &mut info) == 0 {
                return None;
            }
            // A monitor that will not say how it is drawn is taken to be drawn at 100 percent (0 dots per inch say so).
            let (mut across, mut down) = (0u32, 0u32);
            let _ = GetDpiForMonitor(monitor, EFFECTIVE_DPI, &mut across, &mut down);
            Some(Monitor { whole: rect_of(info.monitor), work: rect_of(info.work), dpi: across })
        }
    }

    /// The pixel the pointer is over, or nothing when the system will not say (a desktop that is locked).
    pub fn cursor() -> Option<(i32, i32)> {
        let mut at = Point { x: 0, y: 0 };
        // SAFETY: the call writes the pointer's place into `at`, which is alive.
        let told = unsafe { GetCursorPos(&mut at) };
        (told != 0).then_some((at.x, at.y))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> Rect {
        Rect { left, top, right, bottom }
    }

    fn frame(x: f64, y: f64, w: f64, h: f64) -> Area {
        Area { x, y, w, h }
    }

    fn near(got: f64, want: f64) -> bool {
        (got - want).abs() < 1e-9
    }

    /// Where GPUI puts a window for `frame`, in pixels of the monitor: `panel::options` counts it downwards from the top with the ceiling, and the monitor's
    /// scale makes pixels of the points.
    fn window_on_the_screen(monitor: &Monitor, frame: Area, ceiling: f64) -> Rect {
        let scale = pixels_per_point(monitor.dpi);
        let top = ceiling - frame.y - frame.h;
        let at = |points: f64| (points * scale).round() as i32;
        Rect { left: at(frame.x), top: at(top), right: at(frame.x + frame.w), bottom: at(top + frame.h) }
    }

    /// A monitor of 1920 by 1080 pixels at 100 percent, with a taskbar of 40 pixels at its bottom.
    fn plain() -> Monitor {
        Monitor { whole: rect(0, 0, 1920, 1080), work: rect(0, 0, 1920, 1040), dpi: 96 }
    }

    /// The screens that people have, as their systems tell of them: (what it is, the monitor, the free part in points, the ceiling).
    fn screens() -> Vec<(&'static str, Monitor, Area, f64)> {
        vec![
            ("100 percent, taskbar at the bottom", plain(), frame(0.0, 40.0, 1920.0, 1040.0), 1080.0),
            // 1920 by 1200 at 125 percent is 1536 by 960 points; the taskbar is 48 pixels.
            (
                "125 percent, taskbar at the bottom",
                Monitor { whole: rect(0, 0, 1920, 1200), work: rect(0, 0, 1920, 1152), dpi: 120 },
                frame(0.0, 38.4, 1536.0, 921.6),
                960.0,
            ),
            // 3840 by 2160 at 150 percent is 2560 by 1440 points; the taskbar is 72 pixels.
            (
                "150 percent, taskbar at the bottom",
                Monitor { whole: rect(0, 0, 3840, 2160), work: rect(0, 0, 3840, 2088), dpi: 144 },
                frame(0.0, 48.0, 2560.0, 1392.0),
                1440.0,
            ),
            // The same at 200 percent is 1920 by 1080 points; the taskbar is 96 pixels.
            (
                "200 percent, taskbar at the bottom",
                Monitor { whole: rect(0, 0, 3840, 2160), work: rect(0, 0, 3840, 2064), dpi: 192 },
                frame(0.0, 48.0, 1920.0, 1032.0),
                1080.0,
            ),
            (
                "100 percent, taskbar at the top",
                Monitor { whole: rect(0, 0, 1920, 1080), work: rect(0, 40, 1920, 1080), dpi: 96 },
                frame(0.0, 0.0, 1920.0, 1040.0),
                1080.0,
            ),
            (
                "150 percent, taskbar at the top",
                Monitor { whole: rect(0, 0, 3840, 2160), work: rect(0, 72, 3840, 2160), dpi: 144 },
                frame(0.0, 0.0, 2560.0, 1392.0),
                1440.0,
            ),
            // 80 pixels at 125 percent are 64 points.
            (
                "125 percent, taskbar at the left",
                Monitor { whole: rect(0, 0, 1920, 1200), work: rect(80, 0, 1920, 1200), dpi: 120 },
                frame(64.0, 0.0, 1472.0, 960.0),
                960.0,
            ),
            (
                "150 percent, taskbar at the right",
                Monitor { whole: rect(0, 0, 3840, 2160), work: rect(0, 0, 3744, 2160), dpi: 144 },
                frame(0.0, 0.0, 2496.0, 1440.0),
                1440.0,
            ),
            (
                "200 percent, taskbar at the left",
                Monitor { whole: rect(0, 0, 3840, 2160), work: rect(192, 0, 3840, 2160), dpi: 192 },
                frame(96.0, 0.0, 1824.0, 1080.0),
                1080.0,
            ),
            // A monitor at the left of the primary one starts at a negative x, and keeps its own scale.
            (
                "a monitor at the left of the primary one, 100 percent",
                Monitor { whole: rect(-1920, 0, 0, 1080), work: rect(-1920, 0, 0, 1040), dpi: 96 },
                frame(-1920.0, 40.0, 1920.0, 1040.0),
                1080.0,
            ),
            (
                "a monitor at the left of the primary one, 150 percent",
                Monitor { whole: rect(-3840, 0, 0, 2160), work: rect(-3840, 0, 0, 2088), dpi: 144 },
                frame(-2560.0, 48.0, 2560.0, 1392.0),
                1440.0,
            ),
            // A monitor that is smaller than the primary one and higher: its top is above the primary one's, and its ceiling is measured to its own bottom.
            (
                "a monitor at the left and higher, 100 percent",
                Monitor { whole: rect(-1366, -312, 0, 456), work: rect(-1366, -312, 0, 416), dpi: 96 },
                frame(-1366.0, 40.0, 1366.0, 728.0),
                456.0,
            ),
        ]
    }

    /// One of the screens above, by what it is called there.
    fn named(what: &str) -> Monitor {
        screens().into_iter().find(|(name, ..)| *name == what).unwrap_or_else(|| panic!("no screen is called {what}")).1
    }

    #[test]
    fn the_scale_of_a_monitor_comes_from_its_dots_per_inch() {
        assert_eq!(pixels_per_point(96), 1.0);
        assert_eq!(pixels_per_point(120), 1.25);
        assert_eq!(pixels_per_point(144), 1.5);
        assert_eq!(pixels_per_point(168), 1.75);
        assert_eq!(pixels_per_point(192), 2.0);
        assert_eq!(pixels_per_point(240), 2.5);
    }

    #[test]
    fn a_system_that_says_no_dots_per_inch_is_taken_to_say_a_hundred_percent() {
        assert_eq!(pixels_per_point(0), 1.0);
        let silent = Monitor { dpi: 0, ..plain() };
        assert_eq!(area_of(&silent), area_of(&plain()));
    }

    #[test]
    fn the_free_part_of_a_monitor_is_what_the_taskbar_leaves_at_every_scale_and_edge() {
        for (what, monitor, free, ceiling) in screens() {
            assert_eq!(area_of(&monitor), (free, ceiling), "{what}");
        }
    }

    #[test]
    fn a_taskbar_at_the_bottom_lifts_the_free_part_by_its_height() {
        let (free, ceiling) = area_of(&plain());
        assert_eq!((free.x, free.y, free.w, free.h), (0.0, 40.0, 1920.0, 1040.0));
        assert_eq!(ceiling, 1080.0);
        // Counted upwards the top of the free part is 40 points under the top of the screen, and that is where a window that is laid against it goes.
        assert_eq!(free.y + free.h, ceiling);
    }

    #[test]
    fn a_taskbar_at_the_top_takes_the_free_part_down_from_the_top() {
        let top = Monitor { work: rect(0, 40, 1920, 1080), ..plain() };
        let (free, ceiling) = area_of(&top);
        assert_eq!(free.y, 0.0, "it reaches the bottom of the screen");
        assert_eq!(ceiling - (free.y + free.h), 40.0, "and ends 40 points under the top of it");
    }

    #[test]
    fn a_monitor_at_the_left_of_the_primary_one_has_a_negative_x() {
        let left = Monitor { whole: rect(-1920, 0, 0, 1080), work: rect(-1920, 0, 0, 1040), dpi: 96 };
        let (free, _) = area_of(&left);
        assert_eq!(free.x, -1920.0);
        assert!(free.x + free.w <= 0.0, "none of it is on the primary monitor");
        let (whole, _) = screen_of(&left);
        assert_eq!((whole.x, whole.w), (-1920.0, 1920.0));
    }

    #[test]
    fn the_whole_screen_has_the_taskbar_in_it_and_the_free_part_has_not() {
        for (what, monitor, free, ceiling) in screens() {
            let (whole, same_ceiling) = screen_of(&monitor);
            assert_eq!(same_ceiling, ceiling, "{what}: the two are counted from the same top");
            assert_eq!(whole.y, 0.0, "{what}: the screen starts at the bottom of itself");
            // Its top row of pixels is where GPUI counts it: that many points under the top of the desktop (above it, when negative).
            let top = f64::from(monitor.whole.top) / pixels_per_point(monitor.dpi);
            assert!(near(ceiling - (whole.y + whole.h), top), "{what}: {ceiling} - {whole:?} is not {top}");
            assert!(free.x >= whole.x && free.y >= whole.y, "{what}");
            assert!(free.x + free.w <= whole.x + whole.w && free.y + free.h <= whole.y + whole.h, "{what}: the free part lies in the screen");
            assert!(free.w * free.h < whole.w * whole.h, "{what}: and is smaller, for the taskbar is somewhere");
        }
    }

    #[test]
    fn a_monitor_that_gives_no_free_part_is_free_all_over() {
        let none = Monitor { work: rect(0, 0, 0, 0), ..plain() };
        assert_eq!(area_of(&none), screen_of(&none));
        let upside_down = Monitor { work: rect(0, 1040, 1920, 0), ..plain() };
        assert_eq!(area_of(&upside_down), screen_of(&upside_down));
        let auto_hide = Monitor { work: plain().whole, ..plain() };
        assert_eq!(area_of(&auto_hide), screen_of(&auto_hide), "a taskbar that hides takes nothing");
    }

    #[test]
    fn a_window_that_gpui_places_for_the_free_part_lies_on_its_pixels() {
        for (what, monitor, _, _) in screens() {
            let (free, ceiling) = area_of(&monitor);
            assert_eq!(window_on_the_screen(&monitor, free, ceiling), monitor.work, "{what}");
            let (whole, ceiling) = screen_of(&monitor);
            assert_eq!(window_on_the_screen(&monitor, whole, ceiling), monitor.whole, "{what}");
        }
    }

    #[test]
    fn the_pointer_is_counted_up_from_the_bottom_of_the_monitor_at_every_scale() {
        // The corners and the middle of 1920 by 1080 at 100 percent.
        assert_eq!(pointer_in(&plain(), (0, 0)), (0.0, 1080.0), "the top left corner is at the top");
        assert_eq!(pointer_in(&plain(), (1919, 1079)), (1919.0, 1.0));
        assert_eq!(pointer_in(&plain(), (960, 540)), (960.0, 540.0));
        assert_eq!(pointer_in(&named("125 percent, taskbar at the bottom"), (960, 600)), (768.0, 480.0));
        assert_eq!(pointer_in(&named("150 percent, taskbar at the bottom"), (3000, 1500)), (2000.0, 440.0));
        assert_eq!(pointer_in(&named("200 percent, taskbar at the bottom"), (1000, 400)), (500.0, 880.0));
    }

    #[test]
    fn the_pointer_on_a_monitor_at_the_left_is_at_a_negative_x_which_is_no_place_of_the_rail() {
        assert_eq!(pointer_in(&plain(), (-500, 300)), (-500.0, 780.0));
        let at125 = Monitor { whole: rect(0, 0, 1920, 1200), work: rect(0, 0, 1920, 1152), dpi: 120 };
        assert_eq!(pointer_in(&at125, (-625, 300)), (-500.0, 720.0));
        let (free, _) = area_of(&at125);
        let (x, _) = pointer_in(&at125, (-625, 300));
        assert!(x < free.x, "left of the primary monitor's free part");
    }

    #[test]
    fn the_pointer_over_a_pixel_of_the_free_part_is_in_its_frame_and_the_window_over_it_agrees() {
        for (what, monitor, _, _) in screens() {
            let (free, ceiling) = area_of(&monitor);
            let window = window_on_the_screen(&monitor, free, ceiling);
            let middle = ((window.left + window.right) / 2, (window.top + window.bottom) / 2);
            let (x, y) = pointer_in(&monitor, middle);
            assert!(x > free.x && x < free.x + free.w && y > free.y && y < free.y + free.h, "{what}: {x},{y} is not in {free:?}");
            assert!(near(x, free.x + free.w / 2.0) && near(y, free.y + free.h / 2.0), "{what}: it is in the middle of it");
            // A pixel just outside the window, to its left, is outside the frame too.
            let (outside, _) = pointer_in(&monitor, (window.left - 1, middle.1));
            assert!(outside < free.x, "{what}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn the_system_tells_of_a_primary_monitor_that_holds_its_free_part() {
        let monitor = super::system::primary().expect("a Windows session has a primary monitor");
        assert!(!monitor.whole.is_empty() && !monitor.work.is_empty(), "{monitor:?}");
        assert!(
            monitor.work.left >= monitor.whole.left
                && monitor.work.top >= monitor.whole.top
                && monitor.work.right <= monitor.whole.right
                && monitor.work.bottom <= monitor.whole.bottom,
            "{monitor:?}"
        );
        assert_eq!((monitor.whole.left, monitor.whole.top), (0, 0), "the primary monitor is where the system counts from");
        assert!(monitor.dpi >= 96, "{monitor:?}");
        let (free, ceiling) = super::primary_area().expect("the same, in points");
        let (whole, same) = super::primary_screen().expect("and the whole of it");
        assert_eq!(ceiling, same);
        assert!(free.w > 0.0 && free.h > 0.0 && free.w <= whole.w && free.h <= whole.h, "{free:?} in {whole:?}");
        assert_eq!(ceiling, whole.y + whole.h);
        // The pointer is somewhere, in the same points (a desktop that is locked says none, and then there is nothing to read; on another monitor it may be
        // outside of this one, so only that it is a place is asked).
        if let Some((x, y)) = super::pointer() {
            assert!(x.is_finite() && y.is_finite(), "{x},{y}");
        }
    }
}
