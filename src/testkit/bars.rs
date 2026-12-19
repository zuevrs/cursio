//! Tests only: a display with the task bar along each edge in turn (`BARS`), the windows that the tests of the places of new windows start from (`first_windows`), and where the system puts a window that is asked for
//! at a place (`on_the_desktop`). The places are worked out from numbers alone: no window, no display and no context is asked. Windows counts the place of a window from the corner of what the bar leaves of its
//! display (`config::placement_screens`), so with the bar at the top or at the left a place is the bar's thickness nearer the corner than the desktop's own count (`Room`).

use crate::app::Room;
use gpui_kit::{Bounds, Pixels, WindowBounds, point, px, size};

/// A display as Windows says it, in the desktop's count: what the display is called, the whole of it and what the task bar leaves of it, each as `[left, top, width, height]` in points. The first four are a display
/// of 1920 by 1080 with the bar at the foot, at the top, at the left and at the right; the fifth is at the left of the main display and higher than it, with its bar along the top, so that its corner is negative both ways;
/// the sixth is a 150 percent display at the right of the main one (1920 points are 2880 pixels, so it starts at the point 1280), with its bar at the left.
pub(crate) const BARS: [(&str, [f32; 4], [f32; 4]); 6] = [
    ("bar at the foot", [0.0, 0.0, 1920.0, 1080.0], [0.0, 0.0, 1920.0, 1040.0]),
    ("bar at the top", [0.0, 0.0, 1920.0, 1080.0], [0.0, 40.0, 1920.0, 1040.0]),
    ("bar at the left", [0.0, 0.0, 1920.0, 1080.0], [48.0, 0.0, 1872.0, 1080.0]),
    ("bar at the right", [0.0, 0.0, 1920.0, 1080.0], [0.0, 0.0, 1872.0, 1080.0]),
    ("bar at the top of a display at the left and higher", [-2560.0, -400.0, 2560.0, 1440.0], [-2560.0, -360.0, 2560.0, 1400.0]),
    ("bar at the left of a 150 percent display at the right", [1280.0, 0.0, 1920.0, 1080.0], [1312.0, 0.0, 1888.0, 1080.0]),
];

pub(crate) fn rect(of: [f32; 4]) -> Bounds<Pixels> {
    Bounds::new(point(px(of[0]), px(of[1])), size(px(of[2]), px(of[3])))
}

pub(crate) fn numbers(of: Bounds<Pixels>) -> [f32; 4] {
    [f32::from(of.origin.x), f32::from(of.origin.y), f32::from(of.size.width), f32::from(of.size.height)]
}

/// The room of a display that is `whole` and leaves `work` of itself, counted as Windows counts places (`windows`) or as a Mac does.
pub(crate) fn room_of(whole: [f32; 4], work: [f32; 4], windows: bool) -> Room {
    Room::new(rect(whole), rect(work), windows)
}

/// Where a window that is asked for at the place `asked` (in the system's count) stands on the desktop once Windows has opened it: the system counts a place from the corner of what the bar leaves of the display,
/// which is `work` against the display `whole`.
pub(crate) fn on_the_desktop(asked: Bounds<Pixels>, whole: [f32; 4], work: [f32; 4]) -> [f32; 4] {
    let at = numbers(asked);
    [at[0] + (work[0] - whole[0]), at[1] + (work[1] - whole[1]), at[2], at[3]]
}

/// The two places are the same, to a thousandth of a point.
pub(crate) fn alike(one: [f32; 4], other: [f32; 4]) -> bool {
    one.iter().zip(other).all(|(a, b)| (a - b).abs() <= 0.001)
}

/// All of `window` is inside `room`, to a thousandth of a point.
pub(crate) fn inside(window: [f32; 4], room: [f32; 4]) -> bool {
    window[0] >= room[0] - 0.001 && window[1] >= room[1] - 0.001 && window[0] + window[2] <= room[0] + room[2] + 0.001 && window[1] + window[3] <= room[1] + room[3] + 0.001
}

/// What a window that stands at `desktop` on a Windows display and does not fill it says of itself: `Window::window_bounds` is that place in the system's count, and `Window::bounds` is the desktop's.
pub(crate) fn windowed_at(desktop: [f32; 4], whole: [f32; 4], work: [f32; 4]) -> (WindowBounds, Bounds<Pixels>) {
    let (across, down) = (work[0] - whole[0], work[1] - whole[1]);
    (WindowBounds::Windowed(rect([desktop[0] - across, desktop[1] - down, desktop[2], desktop[3]])), rect(desktop))
}

/// What a window that is maximized says, standing at `area` on the desktop: `Window::window_bounds` is the small place it goes back to (the system's count), and `Window::bounds` is where it stands.
pub(crate) fn maximized_at(area: [f32; 4]) -> (WindowBounds, Bounds<Pixels>) {
    (WindowBounds::Maximized(rect([100.0, 80.0, 1000.0, 700.0])), rect(area))
}

/// What `first_windows` calls each of its windows.
pub(crate) const WELL_INSIDE: &str = "well inside";
pub(crate) const FLUSH: &str = "flush against the right and the foot";
pub(crate) const SMALL_IN_THE_CORNER: &str = "small in that corner";
pub(crate) const FILLING: &str = "filling what the bar leaves";
pub(crate) const STILL_SMALL: &str = "maximized and not yet as big as that";
/// The windows that stand at the right edge and the foot of what the bar leaves of the display, or fill it: a place that is a step from one of them, or that is worked out from its corner, is where a place that is
/// in the wrong count ends past the display.
pub(crate) const AT_AN_EDGE: [&str; 3] = [FLUSH, SMALL_IN_THE_CORNER, FILLING];

/// A first window: what it is called, what it says of itself (`Window::window_bounds` and `Window::bounds`), and where it stands in the desktop's count.
pub(crate) type First = (&'static str, (WindowBounds, Bounds<Pixels>), [f32; 4]);

/// The first windows that the tests start from, on a display. One is well inside what the bar leaves, one is flush against its right edge and its foot, one is a small window in that corner, one fills it, and one is
/// maximized and has not yet taken the whole of it (the system has said so and not yet sized it).
pub(crate) fn first_windows(whole: [f32; 4], work: [f32; 4]) -> Vec<First> {
    let middle = [work[0] + 100.0, work[1] + 80.0, 1000.0, 700.0];
    let corner = [work[0] + work[2] - 1000.0, work[1] + work[3] - 700.0, 1000.0, 700.0];
    let small = [work[0] + work[2] - 600.0, work[1] + work[3] - 400.0, 600.0, 400.0];
    vec![
        (WELL_INSIDE, windowed_at(middle, whole, work), middle),
        (FLUSH, windowed_at(corner, whole, work), corner),
        (SMALL_IN_THE_CORNER, windowed_at(small, whole, work), small),
        (FILLING, maximized_at(work), work),
        (STILL_SMALL, maximized_at(middle), middle),
    ]
}
