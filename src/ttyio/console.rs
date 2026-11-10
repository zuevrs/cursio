//! The console of Windows as the terminal of `ttyio`: how its modes are made for raw keys and for a screen that takes escapes, how wide it is, and how the keys
//! that it holds become the bytes that the reader of a Unix terminal already parses (there is no second key parser).
//!
//! A console keeps its keys as records. Asked for VT input (`ENABLE_VIRTUAL_TERMINAL_INPUT`) it writes each key that has a VT form (an arrow, Delete, Home,
//! Alt and a letter) into its records as the letters of that form, one record for each, so that the letters of the records that a program reads are the bytes
//! that a Unix terminal sends, and Return, Tab, Backspace and Escape are the characters they are there. What is here is the arithmetic of that, which is plain
//! and is run by the tests of every system, and (on Windows only) the calls of the console that use it.
//!
//! What a pseudo-console does not carry is a frame of a window (`ESC ] 7701 ; json BEL`): its input throws away an operating system command, and the letters
//! of a frame must arrive as keys. That is written where the pane's input is (`os_conpty::frames`); here are only the keys read.

#[cfg(windows)]
use std::ffi::c_void;
#[cfg(windows)]
use std::sync::Mutex;
#[cfg(windows)]
use std::time::{Duration, Instant};

/// The flags of a console's input mode (`GetConsoleMode`) that a raw terminal takes away: Control-C as an event and not a key, a line at a time, the echo of
/// what is typed, the events of the window's size and those of the mouse (the keys are all that is read).
#[cfg(any(windows, test))]
const TAKEN_FROM_INPUT: u32 = 0x0001 | 0x0002 | 0x0004 | 0x0008 | 0x0010;
/// `ENABLE_VIRTUAL_TERMINAL_INPUT`: a key that has a VT form is read as the letters of it.
#[cfg(any(windows, test))]
const VIRTUAL_TERMINAL_INPUT: u32 = 0x0200;

/// `ENABLE_PROCESSED_OUTPUT`, `ENABLE_WRAP_AT_EOL_OUTPUT` and `ENABLE_VIRTUAL_TERMINAL_PROCESSING`: what is written has its control letters and its escapes
/// obeyed, and a line that is too long goes on in the next, as on any Unix terminal.
#[cfg(any(windows, test))]
const GIVEN_TO_OUTPUT: u32 = 0x0001 | 0x0002 | 0x0004;
/// `DISABLE_NEWLINE_AUTO_RETURN`: a newline that does not go back to the first column. A terminal that has it set is not the one that a Unix writes to (its
/// newlines are turned into line ends), so it is put down.
#[cfg(any(windows, test))]
const NEWLINE_STAYS: u32 = 0x0008;

/// The input mode of a console whose keys are made raw: what the console had, with what a raw terminal takes away taken away, and VT input asked for. The
/// flags that are not about the keys (quick edit, insert, the extended flags) are left as the person had them.
#[cfg(any(windows, test))]
pub(super) fn raw_input_mode(before: u32) -> u32 {
    (before & !TAKEN_FROM_INPUT) | VIRTUAL_TERMINAL_INPUT
}

/// The output mode of a console that is written to as a terminal is: processed, wrapping, with escapes, and newlines that go back to the first column.
#[cfg(any(windows, test))]
pub(super) fn screen_output_mode(before: u32) -> u32 {
    (before | GIVEN_TO_OUTPUT) & !NEWLINE_STAYS
}

/// How many columns a console's window is wide, from the first and the last column of it (`srWindow.Left` and `.Right`, both inside it). The width of the
/// window is what a person sees; the buffer behind it may be wider. A window that says nothing that makes sense is 80, as on a Unix where the size is unknown.
#[cfg(any(windows, test))]
pub(super) fn window_columns(left: i16, right: i16) -> usize {
    let width = i32::from(right) - i32::from(left) + 1;
    if width > 0 { width as usize } else { 80 }
}

/// UTF-16 units, as a console gives them, made into the UTF-8 bytes that the decoder of keys reads. A pair of units that make one letter is one letter even when
/// the two come apart (a record each, and a read between them); a half that has no other half is the replacement letter, which is what the console's own
/// conversion makes of it.
#[cfg(any(windows, test))]
#[derive(Default)]
pub(super) struct Utf16Bytes {
    high: Option<u16>,
}

#[cfg(any(windows, test))]
impl Utf16Bytes {
    pub(super) fn push(&mut self, unit: u16, out: &mut Vec<u8>) {
        let mut put = |letter: char| {
            let mut bytes = [0_u8; 4];
            out.extend_from_slice(letter.encode_utf8(&mut bytes).as_bytes());
        };
        match (self.high.take(), unit) {
            (Some(high), 0xDC00..=0xDFFF) => {
                put(char::from_u32(0x1_0000 + ((u32::from(high) - 0xD800) << 10) + (u32::from(unit) - 0xDC00)).unwrap_or('\u{fffd}'));
            }
            (pending, unit) => {
                if pending.is_some() {
                    put('\u{fffd}');
                }
                match unit {
                    0xD800..=0xDBFF => self.high = Some(unit),
                    0xDC00..=0xDFFF => put('\u{fffd}'),
                    _ => put(char::from_u32(u32::from(unit)).unwrap_or('\u{fffd}')),
                }
            }
        }
    }
}

/// The letter that a key event of the console's input holds, if it holds one: a key that went down and has a letter. Alt held while the digits of a letter's
/// number are typed on the number pad gives the letter with the key coming UP (`Alt` is `VK_MENU`), and that is a letter too; a key that came up otherwise says
/// nothing that the down did not, and a key with no letter (Shift, a function key that the console did not write out as VT) is none.
#[cfg(any(windows, test))]
pub(super) fn typed_unit(key_down: bool, virtual_key: u16, unit: u16) -> Option<u16> {
    const VK_MENU: u16 = 0x12;
    if unit != 0 && (key_down || virtual_key == VK_MENU) { Some(unit) } else { None }
}

// ---- the calls of the console (Windows only) ----------------------------------------------------------------------------------------

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetStdHandle(which: u32) -> *mut c_void;
    fn GetConsoleMode(handle: *mut c_void, mode: *mut u32) -> i32;
    fn SetConsoleMode(handle: *mut c_void, mode: u32) -> i32;
    fn GetConsoleScreenBufferInfo(handle: *mut c_void, info: *mut ScreenBufferInfo) -> i32;
    fn WaitForSingleObject(handle: *mut c_void, milliseconds: u32) -> u32;
    fn ReadConsoleInputW(handle: *mut c_void, records: *mut InputRecord, count: u32, read: *mut u32) -> i32;
}

/// `CONSOLE_SCREEN_BUFFER_INFO`: the size of the buffer, where the cursor is, the colours, the window (left, top, right, bottom) and the largest it may be.
#[cfg(windows)]
#[repr(C)]
struct ScreenBufferInfo {
    size: [i16; 2],
    cursor: [i16; 2],
    attributes: u16,
    window: [i16; 4],
    largest: [i16; 2],
}

/// `KEY_EVENT_RECORD`.
#[cfg(windows)]
#[repr(C)]
#[derive(Clone, Copy)]
struct KeyEvent {
    key_down: i32,
    repeat: u16,
    virtual_key: u16,
    scan: u16,
    unit: u16,
    state: u32,
}

/// The event of an `INPUT_RECORD`: a key's, or one of the others (mouse, size, menu, focus) that are 16 bytes as well.
#[cfg(windows)]
#[repr(C)]
#[derive(Clone, Copy)]
union Event {
    key: KeyEvent,
    other: [u32; 4],
}

/// `INPUT_RECORD`: 20 bytes, the kind of event (a key's is 1) and the event, which starts on the fourth byte after it.
#[cfg(windows)]
#[repr(C)]
#[derive(Clone, Copy)]
struct InputRecord {
    kind: u16,
    event: Event,
}

#[cfg(windows)]
const KEY_EVENT: u16 = 1;
#[cfg(windows)]
const WAIT_OBJECT_0: u32 = 0;
#[cfg(windows)]
const WAIT_TIMEOUT: u32 = 0x102;
/// How many records are taken from the console in one read, and how many times a key that the console says was pressed that often is repeated at most.
#[cfg(windows)]
const RECORDS_AT_ONCE: usize = 128;
#[cfg(windows)]
const MOST_REPEATED: u16 = 1024;

/// The handle of a standard descriptor: 0 is the keys, 1 the screen and 2 the error output. Any other is none, which no call of the console accepts.
#[cfg(windows)]
fn std_handle(fd: i32) -> usize {
    let which = match fd {
        0 => -10_i32,
        1 => -11,
        2 => -12,
        _ => return 0,
    };
    // SAFETY: asks for the handle of a standard descriptor of this program.
    unsafe { GetStdHandle(which as u32) as usize }
}

/// The mode of the console that a handle is the keys or the screen of: none when it is not one (a pipe, a file, nothing), which is how a program tells that it is run
/// by a terminal.
#[cfg(windows)]
fn mode_of(handle: usize) -> Option<u32> {
    let mut mode = 0_u32;
    // SAFETY: the call writes one number to the pointer that it is given; a handle that is none or is no console's makes it fail.
    (unsafe { GetConsoleMode(handle as *mut c_void, &mut mode) } != 0).then_some(mode)
}

/// Whether the descriptor is a console.
#[cfg(windows)]
pub(super) fn is_console(fd: i32) -> bool {
    mode_of(std_handle(fd)).is_some()
}

/// How wide the console that the descriptor is the screen of is, in columns.
#[cfg(windows)]
pub(super) fn columns(fd: i32) -> usize {
    let handle = std_handle(fd);
    // SAFETY: the call fills in the struct that it is given, which has the layout that the system writes.
    unsafe {
        let mut info: ScreenBufferInfo = std::mem::zeroed();
        if GetConsoleScreenBufferInfo(handle as *mut c_void, &mut info) != 0 {
            return window_columns(info.window[0], info.window[2]);
        }
    }
    80
}

/// What the console was before its keys were made raw, for what puts it back: the handle of its keys and the mode they had, and the same for its screen when
/// the screen is a console too (the keys may come from a console while the screen goes to a file).
#[cfg(windows)]
#[derive(Clone)]
pub(super) struct Saved {
    input: usize,
    input_mode: u32,
    output: Option<(usize, u32)>,
}

/// For `restore_now`, which has nothing to hold the state in: the last console that was made raw.
#[cfg(windows)]
static SAVED: Mutex<Option<Saved>> = Mutex::new(None);

#[cfg(windows)]
fn saved() -> std::sync::MutexGuard<'static, Option<Saved>> {
    SAVED.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Makes the keys of the console that `fd` is raw, and its screen one that takes escapes. None when `fd` is not a console, or the console would not change.
#[cfg(windows)]
pub(super) fn make_raw(fd: i32) -> Option<Saved> {
    let input = std_handle(fd);
    let input_mode = mode_of(input)?;
    // SAFETY: sets the mode of a console's keys, which this program has the handle of.
    if unsafe { SetConsoleMode(input as *mut c_void, raw_input_mode(input_mode)) } == 0 {
        return None;
    }
    let screen = std_handle(1);
    let output = mode_of(screen).map(|mode| {
        let wanted = screen_output_mode(mode);
        if wanted != mode {
            // SAFETY: as above, for the screen. A console that would not take it is left as it was, and what is written to it shows its escapes.
            unsafe { SetConsoleMode(screen as *mut c_void, wanted) };
        }
        (screen, mode)
    });
    let saved = Saved { input, input_mode, output };
    *self::saved() = Some(saved.clone());
    Some(saved)
}

/// Puts the console back as `saved` says it was.
#[cfg(windows)]
pub(super) fn put_back(saved: &Saved) {
    // SAFETY: sets the modes that were read from these handles.
    unsafe {
        SetConsoleMode(saved.input as *mut c_void, saved.input_mode);
        if let Some((screen, mode)) = saved.output {
            SetConsoleMode(screen as *mut c_void, mode);
        }
    }
}

/// `put_back` for what was made raw last, if anything was.
#[cfg(windows)]
pub(super) fn restore_now() {
    if let Some(saved) = self::saved().clone() {
        put_back(&saved);
    }
}

/// What waiting for the keys came to.
#[cfg(windows)]
#[derive(Debug, PartialEq, Eq)]
pub enum Heard {
    /// These bytes were typed (UTF-8, VT for the keys that have a form of it).
    Typed(Vec<u8>),
    /// Nothing came in the time that was given.
    Quiet,
    /// The console cannot be read any more: it is closed.
    Gone,
}

/// The keys of a console, read as the bytes of a Unix terminal. A program reads them from one thread; the console's own conversion of the letters of its records
/// to a code page is not used (a pair of units that make a letter come in two records, and the conversion breaks it): the units are read and made into UTF-8 here.
#[cfg(windows)]
pub struct Keys {
    input: usize,
    units: Utf16Bytes,
}

#[cfg(windows)]
impl Keys {
    /// The keys of the console that the descriptor is the keys of (0).
    pub fn on(fd: i32) -> Keys {
        Keys { input: std_handle(fd), units: Utf16Bytes::default() }
    }

    /// Waits up to `within` for keys, and gives the letters of what came. A record that holds no letter (a key coming up, the focus, a size) is not a key, and
    /// does not end the wait early: a lone Escape is told from the start of an arrow by waiting a moment after it, and a record that is no key must not cut that moment short.
    pub fn wait(&mut self, within: Duration) -> Heard {
        let until = Instant::now() + within;
        loop {
            let left = until.saturating_duration_since(Instant::now());
            let milliseconds = u32::try_from(left.as_millis()).unwrap_or(u32::MAX - 1).min(u32::MAX - 1);
            // SAFETY: waits on the handle of the console's keys, which is signalled while its records are not empty.
            match unsafe { WaitForSingleObject(self.input as *mut c_void, milliseconds) } {
                WAIT_OBJECT_0 => {}
                WAIT_TIMEOUT => return Heard::Quiet,
                _ => return Heard::Gone,
            }
            // SAFETY: all-zero is a valid record; the call writes at most as many as it is told there is room for, and says how many.
            let (records, read) = unsafe {
                let mut records: [InputRecord; RECORDS_AT_ONCE] = std::mem::zeroed();
                let mut read = 0_u32;
                if ReadConsoleInputW(self.input as *mut c_void, records.as_mut_ptr(), RECORDS_AT_ONCE as u32, &mut read) == 0 {
                    return Heard::Gone;
                }
                (records, read as usize)
            };
            let mut bytes = Vec::new();
            for record in &records[..read.min(RECORDS_AT_ONCE)] {
                if record.kind != KEY_EVENT {
                    continue;
                }
                // SAFETY: a record of the kind `KEY_EVENT` holds a key event.
                let key = unsafe { record.event.key };
                if let Some(unit) = typed_unit(key.key_down != 0, key.virtual_key, key.unit) {
                    for _ in 0..key.repeat.clamp(1, MOST_REPEATED) {
                        self.units.push(unit, &mut bytes);
                    }
                }
            }
            if !bytes.is_empty() {
                return Heard::Typed(bytes);
            }
            if Instant::now() >= until {
                return Heard::Quiet;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes_of(units: &[u16]) -> Vec<u8> {
        let mut units_to_bytes = Utf16Bytes::default();
        let mut out = Vec::new();
        for unit in units {
            units_to_bytes.push(*unit, &mut out);
        }
        out
    }

    #[test]
    fn the_keys_of_a_console_are_made_raw_and_vt_and_what_is_not_about_the_keys_is_left() {
        // (what the console had, what it is made to have): a console as a window of cmd has it (0x1f7: processed, line, echo, mouse, insert, quick edit, extended, auto position)
        // loses the first four flags that are about keys, keeps the rest, and asks for VT.
        for (before, raw) in [
            (0x01f7_u32, 0x01e0_u32 | 0x0200),
            (0x0000, 0x0200),
            (0x0200, 0x0200),
            (0x0007, 0x0200),
            (0x00d7, 0x00c0 | 0x0200),
            (0x0018, 0x0200),
            (0x0e0f, 0x0e00 | 0x0200),
        ] {
            assert_eq!(raw_input_mode(before), raw, "from {before:#x}");
            assert_eq!(raw_input_mode(raw), raw, "a console that is raw is left as it is: {before:#x}");
        }
        assert_eq!(raw_input_mode(0x01f7) & 0x0001, 0, "Control-C is a key");
        assert_eq!(raw_input_mode(0x01f7) & 0x0002, 0, "not a line at a time");
        assert_eq!(raw_input_mode(0x01f7) & 0x0004, 0, "no echo");
        assert_ne!(raw_input_mode(0x01f7) & 0x0040, 0, "quick edit is the person's own choice, as it was");
    }

    #[test]
    fn the_screen_of_a_console_takes_escapes_wraps_and_returns_to_the_first_column() {
        for (before, shown) in [(0x0000_u32, 0x0007_u32), (0x0003, 0x0007), (0x0008, 0x0007), (0x000f, 0x0007), (0x0007, 0x0007), (0x0010, 0x0017), (0x0108, 0x0107)] {
            assert_eq!(screen_output_mode(before), shown, "from {before:#x}");
            assert_eq!(screen_output_mode(shown), shown, "a screen that is as wanted is left as it is: {before:#x}");
        }
    }

    #[test]
    fn the_width_of_a_console_is_that_of_its_window_and_a_window_that_makes_no_sense_is_80() {
        assert_eq!(window_columns(0, 99), 100);
        assert_eq!(window_columns(0, 0), 1);
        assert_eq!(window_columns(10, 129), 120, "a window that is scrolled sideways is as wide as it is");
        assert_eq!(window_columns(0, i16::MAX), 32_768);
        assert_eq!(window_columns(5, 4), 80);
        assert_eq!(window_columns(0, -1), 80);
        assert_eq!(window_columns(i16::MIN, i16::MAX), 65_536);
    }

    #[test]
    fn units_are_made_into_utf8_and_a_pair_that_comes_apart_is_one_letter() {
        assert_eq!(bytes_of(&[0x61, 0x62]), b"ab");
        assert_eq!(bytes_of(&[0x1b, 0x5d, 0x07]), b"\x1b]\x07");
        assert_eq!(bytes_of(&[0x043f, 0x0440]), "пр".as_bytes());
        assert_eq!(bytes_of(&[0x20ac]), "€".as_bytes());
        // An emoji is a pair of units, and each of the two was a record of its own.
        assert_eq!(bytes_of(&[0xD83D, 0xDE00]), "😀".as_bytes());
        let mut units = Utf16Bytes::default();
        let mut out = Vec::new();
        units.push(0xD83D, &mut out);
        assert_eq!(out, b"", "the half is held");
        units.push(0xDE00, &mut out);
        assert_eq!(out, "😀".as_bytes(), "and joined with the other half when it comes, after a read");
        // A half that has no other is the replacement letter, and what comes after it is not lost.
        assert_eq!(bytes_of(&[0xD83D, 0x61]), "\u{fffd}a".as_bytes());
        assert_eq!(bytes_of(&[0xDE00, 0x61]), "\u{fffd}a".as_bytes());
        assert_eq!(bytes_of(&[0xD83D, 0xD83D, 0xDE00]), "\u{fffd}😀".as_bytes());
    }

    #[test]
    fn a_key_event_holds_a_letter_when_it_went_down_or_is_the_alt_that_composed_one() {
        const VK_A: u16 = 0x41;
        const VK_MENU: u16 = 0x12;
        const VK_SHIFT: u16 = 0x10;
        assert_eq!(typed_unit(true, VK_A, 0x61), Some(0x61), "a key that went down");
        assert_eq!(typed_unit(true, 0, 0x5d), Some(0x5d), "a letter with no key of its own (vk 0)");
        assert_eq!(typed_unit(false, VK_A, 0x61), None, "the same key coming up says nothing more");
        assert_eq!(typed_unit(false, VK_MENU, 0x5d), Some(0x5d), "a letter made with Alt and the number pad comes with the key-up of Alt");
        assert_eq!(typed_unit(true, VK_SHIFT, 0), None, "a key with no letter");
        assert_eq!(typed_unit(false, VK_MENU, 0), None, "Alt that composed nothing");
        assert_eq!(typed_unit(true, VK_MENU, 0), None);
    }
}
