//! The scale of the window, told as Windows tells it. A PC's window has the scale of the screen that it is on (125, 150, 200 per cent), and a screen of
//! another scale cannot be borrowed to look at one: the setting of the display is the person's. What a window is told when it moves to a screen of another
//! scale is `WM_DPICHANGED`, with the new dpi in its `wparam` and, in its `lparam`, the rectangle that it has there; it takes its scale from that and is drawn
//! again. The `dpi` step sends that message to the window of the run and to no other: the app is laid out, drawn and photographed at that scale, and the
//! display, the screen and every other window stay as they were.

/// The dpi of a screen at `percent` of the usual size: 96 at 100, 120 at 125, 144 at 150, 192 at 200. None for a number that no screen has.
#[cfg(any(windows, test))]
pub fn dpi_of(percent: f32) -> Option<u32> {
    (25.0..=500.0).contains(&percent).then(|| (96.0 * percent / 100.0).round() as u32)
}

/// The rectangle `[left, top, right, bottom]` that a window of `rect` has once its scale goes from `from` to `to`: the same corner, and as many points across
/// and down as before.
#[cfg(any(windows, test))]
pub fn rect_after(rect: [i32; 4], from: f32, to: f32) -> [i32; 4] {
    let [left, top, right, bottom] = rect;
    let grown = |length: i32| (length as f32 * to / from).round() as i32;
    [left, top, left + grown(right - left), top + grown(bottom - top)]
}

/// The number that the system knows a window of GPUI by, when it knows it by one.
#[cfg(windows)]
pub fn handle_of(window: &gpui_kit::Window) -> Option<isize> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
        _ => None,
    }
}

#[cfg(windows)]
pub use native::tell;

#[cfg(windows)]
mod native {
    #[repr(C)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetWindowRect(window: isize, rect: *mut Rect) -> i32;
        fn SendMessageW(hwnd: isize, message: u32, wparam: usize, lparam: isize) -> isize;
    }

    const WM_DPICHANGED: u32 = 0x02E0;

    /// Tells the window `handle`, which is drawn at `from` times 96 dpi, that it is on a screen of `dpi`. The message is sent and not posted (the system refuses to post one that
    /// carries a pointer): the window has taken its scale when this returns, so it is not called from inside a call that holds the app.
    pub fn tell(handle: isize, from: f32, dpi: u32) -> Result<(), String> {
        let mut rect = Rect { left: 0, top: 0, right: 0, bottom: 0 };
        // SAFETY: `rect` is a whole RECT that the call fills in; a number that is no window is refused by the call.
        if unsafe { GetWindowRect(handle, &mut rect) } == 0 {
            return Err("the system has no rectangle for the window".to_string());
        }
        let [left, top, right, bottom] = super::rect_after([rect.left, rect.top, rect.right, rect.bottom], from, dpi as f32 / 96.0);
        let suggested = Rect { left, top, right, bottom };
        let both_ways = ((dpi as usize) << 16) | dpi as usize;
        // SAFETY: the window reads the pointer as a RECT, which it is, while the call lasts, and the call does not return before it has.
        unsafe { SendMessageW(handle, WM_DPICHANGED, both_ways, std::ptr::from_ref(&suggested) as isize) };
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_screen_of_a_hundred_and_fifty_per_cent_is_a_hundred_and_forty_four_dpi_and_a_number_that_no_screen_has_is_none() {
        assert_eq!(dpi_of(100.0), Some(96));
        assert_eq!(dpi_of(125.0), Some(120));
        assert_eq!(dpi_of(150.0), Some(144));
        assert_eq!(dpi_of(200.0), Some(192));
        assert_eq!(dpi_of(350.0), Some(336));
        for no_screen in [0.0, 10.0, 24.9, 500.1, 1000.0, -150.0, f32::NAN, f32::INFINITY] {
            assert_eq!(dpi_of(no_screen), None, "{no_screen} per cent is no screen");
        }
    }

    #[test]
    fn a_window_that_goes_to_another_scale_keeps_its_corner_and_its_points_and_grows_its_pixels() {
        // 1260 by 860 pixels at 125 per cent is 1008 by 688 points: 1512 by 1032 pixels at 150 and 2016 by 1376 at 200.
        assert_eq!(rect_after([100, 50, 1360, 910], 1.25, 1.5), [100, 50, 1612, 1082]);
        assert_eq!(rect_after([100, 50, 1360, 910], 1.25, 2.0), [100, 50, 2116, 1426]);
        assert_eq!(rect_after([-32000, -32000, -30000, -31000], 2.0, 1.0), [-32000, -32000, -31000, -31500], "the corner may be off the screen");
        assert_eq!(rect_after([0, 0, 1180, 760], 1.0, 1.0), [0, 0, 1180, 760], "the same scale is the same rectangle");
    }
}
