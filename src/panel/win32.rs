//! Native operations for share panels. Keep the arithmetic available to tests on every host.

const WS_EX_TRANSPARENT: u32 = 0x20;
const WS_EX_LAYERED: u32 = 0x80000;
const WS_EX_NOACTIVATE: u32 = 0x08000000;

fn click_style(style: u32, enabled: bool) -> u32 {
    let mask = WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_NOACTIVATE;
    if enabled { style | mask } else { style & !mask }
}

/// Enter and Escape belong to the IME until Windows has finished composing.
/// An inactive field can retain GPUI focus after switching applications.
fn accepts_key(foreground: bool, focused: bool, composing: bool) -> bool {
    foreground && focused && !composing
}

/// Physical desktop pixels. Keep negative monitor origins and leave room for the far edges.
fn panel_rect(x: f64, y: f64, w: f64, h: f64) -> Option<(i32, i32, i32, i32)> {
    if ![x, y, w, h].into_iter().all(f64::is_finite) || w <= 0.0 || h <= 0.0 {
        return None;
    }
    let width = (w.round() as i32).max(1);
    let height = (h.round() as i32).max(1);
    Some(((x.round() as i32).min(i32::MAX - width), (y.round() as i32).min(i32::MAX - height), width, height))
}

#[cfg(windows)]
pub(super) use native::{install_strip, focus_strip, accepts_strip_key, move_panel, set_capture_excluded, set_click_through};

#[cfg(windows)]
mod native {
    use std::io;
    use crate::screen::attended_guard::controls::register_marks;
    use windows::Win32::Foundation::{ERROR_SUCCESS, GetLastError, HWND, SetLastError};
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowDisplayAffinity, GetWindowLongPtrW, GWL_EXSTYLE, SetWindowDisplayAffinity,
        SetWindowLongPtrW, SetWindowPos, SWP_NOACTIVATE, SWP_NOZORDER, WDA_EXCLUDEFROMCAPTURE, WDA_NONE,
    };

    use windows::Win32::{
        Foundation::{LPARAM, LRESULT, WPARAM},
        UI::{
            Input::KeyboardAndMouse::{GetFocus, SetFocus},
            Shell::{DefSubclassProc, GetWindowSubclass, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::{GetForegroundWindow, MA_NOACTIVATE, SetForegroundWindow,
                WM_IME_STARTCOMPOSITION, WM_IME_ENDCOMPOSITION, WM_KILLFOCUS, WM_MOUSEACTIVATE, WM_NCDESTROY},
        },
    };

    // The subclass data is a single composition flag, never a pointer into GPUI.
    unsafe extern "system" fn strip(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM, id: usize, _: usize) -> LRESULT {
        // SAFETY: this callback only touches its own live window and forwards
        // all IME messages to GPUI for marked text and commit processing.
        unsafe {
            match message {
                WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
                WM_IME_STARTCOMPOSITION | WM_IME_ENDCOMPOSITION | WM_KILLFOCUS => {
                    let _ = SetWindowSubclass(hwnd, Some(strip), id, usize::from(message == WM_IME_STARTCOMPOSITION));
                }
                WM_NCDESTROY => { let _ = RemoveWindowSubclass(hwnd, Some(strip), id); }
                _ => {}
            }
            DefSubclassProc(hwnd, message, w, l)
        }
    }

    pub(crate) fn install_strip(hwnd: HWND) -> bool {
        // SAFETY: the hidden strip is owned by this UI thread.
        unsafe { SetWindowSubclass(hwnd, Some(strip), 1, 0).as_bool() }
    }

    pub(crate) fn focus_strip(hwnd: HWND) -> bool {
        // SAFETY: called only by an explicit press inside this strip's field.
        // SetFocus returns the previous focus, which may legitimately be null.
        unsafe {
            if GetForegroundWindow() != hwnd && !SetForegroundWindow(hwnd).as_bool() { return false }
            if GetForegroundWindow() != hwnd { return false }
            let _ = SetFocus(Some(hwnd));
            GetForegroundWindow() == hwnd && GetFocus() == hwnd
        }
    }

    pub(crate) fn accepts_strip_key(hwnd: HWND) -> bool {
        let mut composing = 0;
        // SAFETY: the subclass only stores a scalar. A missing hook fails closed.
        unsafe {
            GetWindowSubclass(hwnd, Some(strip), 1, Some(&mut composing)).as_bool()
                && super::accepts_key(GetForegroundWindow() == hwnd, GetFocus() == hwnd, composing != 0)
        }
    }

    /// The caller must keep the panel hidden on failure, including when the system
    /// accepted a request but reports a different effective affinity.
    pub(crate) fn set_capture_excluded(hwnd: HWND, exclude: bool) -> io::Result<()> {
        if !exclude { register_marks(hwnd.0 as u64, false); }
        let wanted = if exclude { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE };
        let mut actual = 0;
        unsafe {
            SetWindowDisplayAffinity(hwnd, wanted)?;
            GetWindowDisplayAffinity(hwnd, &mut actual)?;
        }
        if actual != wanted.0 {
            return Err(io::ErrorKind::Unsupported.into());
        }
        Ok(())
    }

    /// Both style calls may return zero on success when there was no previous style.
    fn checked_style(call: impl FnOnce() -> isize) -> io::Result<isize> {
        unsafe { SetLastError(ERROR_SUCCESS) };
        let value = call();
        if value == 0 {
            let error = unsafe { GetLastError() };
            if error != ERROR_SUCCESS {
                return Err(io::Error::from_raw_os_error(error.0 as i32));
            }
        }
        Ok(value)
    }

    unsafe extern "system" fn marks(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM, id: usize, _: usize) -> LRESULT {
        // SAFETY: retire the identity before Windows can reuse this handle.
        unsafe {
            if message == WM_NCDESTROY {
                register_marks(hwnd.0 as u64, false);
                let _ = RemoveWindowSubclass(hwnd, Some(marks), id);
            }
            DefSubclassProc(hwnd, message, w, l)
        }
    }

    pub(crate) fn set_click_through(hwnd: HWND, enabled: bool) -> io::Result<()> {
        register_marks(hwnd.0 as u64, false);
        let old = checked_style(|| unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) })? as u32;
        let new = super::click_style(old, enabled);
        if new != old {
            checked_style(|| unsafe { SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new as isize) })?;
        }
        if enabled {
            // The share panel is still hidden. Only the passive marks path
            // requests click-through, after capture exclusion was installed.
            let style = checked_style(|| unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) })? as u32;
            let mut affinity = 0;
            // SAFETY: the live panel belongs to this UI thread.
            unsafe {
                GetWindowDisplayAffinity(hwnd, &mut affinity)?;
                if affinity != WDA_EXCLUDEFROMCAPTURE.0 || style != super::click_style(style, true)
                    || !SetWindowSubclass(hwnd, Some(marks), 1, 0).as_bool() {
                    return Err(io::ErrorKind::PermissionDenied.into());
                }
            }
            register_marks(hwnd.0 as u64, true);
        }
        Ok(())
    }

    pub(crate) fn move_panel(hwnd: HWND, x: f64, y: f64, w: f64, h: f64) -> io::Result<()> {
        let (x, y, w, h) = super::panel_rect(x, y, w, h).ok_or(io::ErrorKind::InvalidInput)?;
        unsafe { SetWindowPos(hwnd, None, x, y, w, h, SWP_NOACTIVATE | SWP_NOZORDER) }?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_keys_require_native_focus_and_a_finished_composition() {
        assert!(!accepts_key(false, false, false));
        assert!(!accepts_key(true, false, false));
        assert!(!accepts_key(true, true, true));
        assert!(accepts_key(true, true, false));
        assert!(!accepts_key(false, true, false));
    }

    #[test]
    fn click_through_preserves_other_style_bits_and_is_idempotent() {
        let other = 0x80000088;
        let through = click_style(other, true);
        assert_eq!(through, other | WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_NOACTIVATE);
        assert_eq!(click_style(through, true), through);
        assert_eq!(click_style(through, false), other);
        assert_eq!(click_style(other, false), other);
    }

    #[test]
    fn panel_edges_fit_signed_coordinates_on_secondary_displays() {
        assert_eq!(panel_rect(-1200.6, -80.3, 0.3, 60.7), Some((-1201, -80, 1, 61)));
        let (x, y, w, h) = panel_rect(1e30, 1e30, 5.0, 1e30).unwrap();
        assert_eq!((x + w, y + h), (i32::MAX, i32::MAX));
        assert_eq!(panel_rect(f64::NAN, 1.0, 2.0, 3.0), None);
        assert_eq!(panel_rect(0.0, 0.0, 0.0, 1.0), None);
    }
}
