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

/// The layout in use on Windows, as GPUI's own mapper reads it there (`gpui-pre-windows` `keyboard.rs`): for each key of the main block, found by its scan code, what
/// `MapVirtualKeyW` and `ToUnicode` make of it with nothing held and with Shift. Only the twins of the chords are made from it (`Layout::windows`). Nothing where the
/// system is not Windows, and in every test, as `read`.
pub fn read_windows() -> Option<Layout> {
    if cfg!(test) {
        return None;
    }
    #[cfg(windows)]
    {
        win::read()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// The layout that the system has under `handle` (an entry of `GetKeyboardLayoutList`), read as `read_windows` reads the one in use. For the tests that ask what the layouts of a session type without loading or switching one.
#[cfg(all(test, windows))]
pub(crate) fn read_handle(handle: isize) -> Option<Layout> {
    win::read_for(handle)
}

#[cfg(windows)]
mod win {
    use super::super::layout::{Layout, SCAN_CODES};

    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetKeyboardLayout(thread: u32) -> isize;
        fn MapVirtualKeyExW(code: u32, map_type: u32, layout: isize) -> u32;
        fn ToUnicodeEx(vkey: u32, scan: u32, state: *const u8, buffer: *mut u16, length: i32, flags: u32, layout: isize) -> i32;
    }

    const MAPVK_VK_TO_CHAR: u32 = 2;
    const MAPVK_VSC_TO_VK_EX: u32 = 3;
    const VK_SHIFT: usize = 0x10;
    /// `ToUnicode` flag: the keyboard state of the thread (a dead key waiting) is left as it was.
    const KEEP_STATE: u32 = 0x4;

    /// The layout of this thread, which is the one that GPUI names a press by (the window's keys come on this thread).
    pub fn read() -> Option<Layout> {
        // SAFETY: a call with no argument that gives a handle, which is only handed to the two calls below.
        read_for(unsafe { GetKeyboardLayout(0) })
    }

    /// The layout with this handle: the same two calls that name a press, made for each scan code of the main block with the layout given and not the thread's.
    pub fn read_for(layout: isize) -> Option<Layout> {
        if layout == 0 {
            return None;
        }
        let mut shift_held = [0u8; 256];
        shift_held[VK_SHIFT] = 0x80;
        let mut keys = Vec::with_capacity(SCAN_CODES.len());
        for scan in SCAN_CODES {
            // SAFETY: the calls are the system's, asked about a layout handle and a scan code; the buffer is eight units long and its length is told with it.
            let cells = unsafe {
                let vkey = MapVirtualKeyExW(scan, MAPVK_VSC_TO_VK_EX, layout);
                if vkey == 0 {
                    [String::new(), String::new()]
                } else {
                    // The high word of the answer is the dead key flag, the low word the character (`get_key_from_vkey`), in small letters if it is ASCII.
                    let typed = MapVirtualKeyExW(vkey, MAPVK_VK_TO_CHAR, layout);
                    let plain = char::from_u32(typed & 0xFFFF).filter(|c| *c != '\0').map(|c| c.to_ascii_lowercase().to_string()).unwrap_or_default();
                    // `generate_key_char`: what is typed, a dead key by its mark, and nothing for a control character.
                    let mut buffer = [0u16; 8];
                    let length = ToUnicodeEx(vkey, scan, shift_held.as_ptr(), buffer.as_mut_ptr(), buffer.len() as i32, KEEP_STATE, layout);
                    let shifted = match length {
                        length if length > 0 => String::from_utf16(&buffer[..length as usize]).ok().filter(|text| text.chars().next().is_some_and(|c| !c.is_control())),
                        length if length < 0 => String::from_utf16(&buffer[..(-length) as usize]).ok(),
                        _ => None,
                    };
                    [plain, shifted.unwrap_or_default()]
                }
            };
            keys.push(cells);
        }
        Some(Layout::windows(keys))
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

/// The layouts of the fixtures (`win_layout_fixtures_tests`) against the system's own answer: each is loaded by the id Windows has for it (loading adds it to what this process
/// can ask about, and activates nothing), and `win::read_for` is asked what it types. A row of the fixtures that a later Windows changes fails here and not in the keys.
#[cfg(all(test, windows))]
mod windows_tests {
    use super::super::chord::Mods;
    use super::super::layout::POSITIONS;
    use super::super::win_layout_fixtures_tests::layouts;
    use super::win;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn LoadKeyboardLayoutW(klid: *const u16, flags: u32) -> isize;
    }

    fn load(klid: &str) -> isize {
        let wide: Vec<u16> = klid.encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: the id is a NUL-ended text that lives through the call, and the flags (none) ask for no activation.
        unsafe { LoadKeyboardLayoutW(wide.as_ptr(), 0) }
    }

    #[test]
    fn the_fixtures_are_what_windows_says_of_each_key_of_each_layout() {
        for (name, klid, fixture) in layouts() {
            let handle = load(klid);
            assert_ne!(handle, 0, "{name}: Windows has no layout {klid}");
            let read = win::read_for(handle).unwrap_or_else(|| panic!("{name}: the layout {klid} is not read"));
            for (position, (_, legend)) in POSITIONS.iter().enumerate() {
                for held in [Mods::NONE, Mods::NONE.with_shift(true)] {
                    assert_eq!(read.delivered(position, held), fixture.delivered(position, held), "{name} ({klid}), the key of {legend:?} with {held:?}");
                }
            }
        }
    }

    #[test]
    fn a_russian_key_of_a_letter_is_named_by_its_latin_letter_and_the_signs_by_what_they_type() {
        // The fact that k3 stands on, asked of the system: GPUI names a letter by its virtual key, which is Latin on a Russian layout (Control and the key that types `с` is `ctrl-c`),
        // and a sign by what the key types (the key of `]` types `ъ`, with Shift and Control held `ctrl-Ъ`).
        let russian = win::read_for(load("00000419")).expect("the Russian layout is read");
        let at = |legend: &str| POSITIONS.iter().position(|(_, one)| *one == legend).expect("a key of the main block");
        let control = Mods { ctrl: true, ..Mods::NONE };
        assert_eq!(russian.delivered(at("c"), control).unparse(), "ctrl-c");
        assert_eq!(russian.delivered(at("]"), control).unparse(), "ctrl-ъ");
        assert_eq!(russian.delivered(at("]"), control.with_shift(true)).unparse(), "ctrl-Ъ");
    }
}