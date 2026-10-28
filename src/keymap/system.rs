//! Reads the keyboard layout in use from the system, the way GPUI reads it to name a key press: the same two calls (`TISCopyCurrentKeyboardLayoutInputSource`
//! for the layout and `UCKeyTranslate` for each key in each state, a dead key flushed with a press of Space), made for the 48 keys of the main block
//! in the four states that `keymap::layout` models. Nothing is written or changed anywhere: the system is only asked.
//!
//! The calls are the system's own text services and belong to the main thread, which is where the window's keymap is put together and where the
//! system says the layout changed. A test never asks (it would be a guess at the machine's keyboard): `read` is none there, and the tests of the layouts
//! give `Layout` its own tables.

use super::layout::Layout;
use std::collections::HashMap;

/// The layout in use with the table of moved shortcuts that goes with it (GPUI keeps that, per layout, and the caller hands it over); none where the
/// system cannot say (a platform that is not macOS, an input source with no layout data, and every test).
pub fn read(moved: HashMap<char, char>) -> Option<Layout> {
    if cfg!(test) {
        return None;
    }
    #[cfg(target_os = "macos")]
    {
        mac::read(moved)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = moved;
        None
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use super::super::layout::{Layout, POSITIONS};
    use std::collections::HashMap;
    use std::ffi::c_void;

    #[link(name = "Carbon", kind = "framework")]
    unsafe extern "C" {
        fn TISCopyCurrentKeyboardLayoutInputSource() -> *const c_void;
        fn TISGetInputSourceProperty(source: *const c_void, key: *const c_void) -> *const c_void;
        static kTISPropertyUnicodeKeyLayoutData: *const c_void;
        fn UCKeyTranslate(
            layout: *const c_void,
            key_code: u16,
            key_action: u16,
            modifier_state: u32,
            keyboard_type: u32,
            options: u32,
            dead_key_state: *mut u32,
            max_length: usize,
            actual_length: *mut usize,
            text: *mut u16,
        ) -> i32;
        fn LMGetKbdType() -> u8;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFDataGetBytePtr(data: *const c_void) -> *const u8;
        fn CFRelease(object: *const c_void);
    }

    /// The states of a key that GPUI reads, as `UCKeyTranslate` takes them (the modifier key bits shifted down a byte): none, Shift, Command, both.
    const STATES: [u32; 4] = [0, 2, 1, 3];
    const SPACE: u16 = 49;

    pub fn read(moved: HashMap<char, char>) -> Option<Layout> {
        // SAFETY: the calls below are the system's, made on the main thread with a layout that stays alive until it is released at the end; the
        // buffer is four units long and its length is told with it.
        unsafe {
            let source = TISCopyCurrentKeyboardLayoutInputSource();
            if source.is_null() {
                return None;
            }
            let data = TISGetInputSourceProperty(source, kTISPropertyUnicodeKeyLayoutData);
            if data.is_null() {
                CFRelease(source);
                return None;
            }
            let layout = CFDataGetBytePtr(data) as *const c_void;
            let keyboard_type = u32::from(LMGetKbdType());
            let mut keys = Vec::with_capacity(POSITIONS.len());
            for (code, _) in POSITIONS {
                let mut cells: [String; 4] = Default::default();
                for (cell, state) in cells.iter_mut().zip(STATES) {
                    let mut dead = 0u32;
                    let mut text = [0u16; 4];
                    let mut length = 0usize;
                    UCKeyTranslate(layout, code, 0, state, keyboard_type, 0, &mut dead, text.len(), &mut length, text.as_mut_ptr());
                    // A dead key types nothing by itself: a press of Space after it says what it is, as GPUI does.
                    if dead != 0 {
                        UCKeyTranslate(layout, SPACE, 0, state, keyboard_type, 0, &mut dead, text.len(), &mut length, text.as_mut_ptr());
                    }
                    *cell = String::from_utf16(&text[..length.min(text.len())]).unwrap_or_default();
                }
                keys.push(cells);
            }
            CFRelease(source);
            Some(Layout::new(keys, moved))
        }
    }
}
