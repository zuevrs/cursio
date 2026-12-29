//! What the keyboard layouts that this Windows session already has make of a press, asked of the system the way GPUI asks it of a key that goes down (`process_key` of `events.rs` and `get_keystroke_key` of `keyboard.rs` in
//! `gpui-pre-windows`), with the states of the modifiers made up: no key is pressed, nothing is typed or sent, no hook is set, and no layout is loaded, unloaded or switched to (the audit of `windows_layout_audit_tests`
//! loads layouts, and nothing here does). The layouts are the ones that `GetKeyboardLayoutList` says the session has; `ToUnicodeEx` is asked with bit 2 of the flags, which leaves a dead key that is waiting as it was.
//!
//! The answer is what a PC's window is told with a press: the key as GPUI names it, the modifiers (AltGr arrives as Control and Alt together), the text that the layout makes of it, and the word that the text is what is meant
//! (`prefer_character_input`). The tests here say which presses Windows calls text: AltGr, the dead keys (with Alt too), and four of Hebrew's with Control. `app/win_text_presses_tests.rs` and
//! `view/altgr_window_tests.rs` send these presses through a window and a pane.
//!
//! A layout that the session does not have is a `SKIPPED:` line and no failure; a session with no layout that types with AltGr is a `BLOCKED:` line, and nothing is then said of AltGr. What is asked here is the layouts'
//! answer: no hand pressed a key, and no input method (an IME) is among the layouts, so nothing here says how a physical AltGr key or an input method behaves.

use super::chord::Mods;
use super::layout::{Layout, POSITIONS, SCAN_CODES};
use super::win_layout_fixtures_tests::layouts as fixtures;
use super::win_press_fixtures_tests::{DEAD, DEAD_UNDER_ALTGR, dead_mark, dead_mark_under_altgr, words};
use gpui_kit::{KeyDownEvent, Keystroke, Modifiers};
use std::sync::OnceLock;

#[link(name = "user32")]
unsafe extern "system" {
    fn GetKeyboardLayout(thread: u32) -> isize;
    fn GetKeyboardLayoutList(count: i32, list: *mut isize) -> i32;
    fn MapVirtualKeyExW(code: u32, map_type: u32, layout: isize) -> u32;
    fn ToUnicodeEx(vkey: u32, scan: u32, state: *const u8, buffer: *mut u16, length: i32, flags: u32, layout: isize) -> i32;
}

const MAPVK_VK_TO_CHAR: u32 = 2;
const MAPVK_VSC_TO_VK_EX: u32 = 3;
/// `ToUnicode` flags: bit 2 leaves the dead key that is waiting in the thread alone. GPUI asks `process_key` with it (0x4) and the name of a key with bit 0 as well (0x5).
const KEEP_STATE: u32 = 0x4;
const GPUI_NAME_FLAGS: u32 = 0x5;
const VK_SHIFT: usize = 0x10;
const VK_CONTROL: usize = 0x11;
const VK_MENU: usize = 0x12;
const VK_LSHIFT: usize = 0xA0;
const VK_LCONTROL: usize = 0xA2;
const VK_RCONTROL: usize = 0xA3;
const VK_LMENU: usize = 0xA4;
const VK_RMENU: usize = 0xA5;
const VK_LWIN: usize = 0x5B;
const VK_RWIN: usize = 0x5C;

/// The modifiers that a press is made with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Held {
    pub(crate) words: &'static str,
    pub(crate) shift: bool,
    pub(crate) control: bool,
    pub(crate) alt: bool,
    /// Whether the Alt that is held is the right one, AltGr's own key: the state of the keyboard says which, and the translation is the same for the left Alt held with Control.
    right_alt: bool,
}

/// The states that a press is asked in: nothing, Shift, Control, Control and Shift, Alt, Alt and Shift, AltGr, AltGr and Shift, and the left Alt with Control (with and without Shift), which a keyboard with no AltGr key sends.
pub(crate) const STATES: [Held; 10] = [
    Held { words: "plain", shift: false, control: false, alt: false, right_alt: false },
    Held { words: "shift", shift: true, control: false, alt: false, right_alt: false },
    Held { words: "ctrl", shift: false, control: true, alt: false, right_alt: false },
    Held { words: "ctrl+shift", shift: true, control: true, alt: false, right_alt: false },
    Held { words: "alt", shift: false, control: false, alt: true, right_alt: false },
    Held { words: "alt+shift", shift: true, control: false, alt: true, right_alt: false },
    Held { words: "altgr", shift: false, control: true, alt: true, right_alt: true },
    Held { words: "altgr+shift", shift: true, control: true, alt: true, right_alt: true },
    Held { words: "ctrl+alt", shift: false, control: true, alt: true, right_alt: false },
    Held { words: "ctrl+alt+shift", shift: true, control: true, alt: true, right_alt: false },
];

/// The keyboard state of a thread with these keys down, as `GetKeyboardState` says it: the generic bit and the side of each modifier.
fn state_of(held: Held) -> [u8; 256] {
    let mut state = [0u8; 256];
    if held.shift {
        state[VK_SHIFT] = 0x80;
        state[VK_LSHIFT] = 0x80;
    }
    if held.control {
        state[VK_CONTROL] = 0x80;
        state[VK_LCONTROL] = 0x80;
    }
    if held.alt {
        state[VK_MENU] = 0x80;
        state[if held.right_alt { VK_RMENU } else { VK_LMENU }] = 0x80;
    }
    state
}

/// What `ToUnicodeEx` says of a key in a state: the length that it answers (negative for a dead key, which is then the mark) and the text.
fn translate(handle: isize, vkey: u32, scan: u32, state: &[u8; 256], flags: u32) -> (i32, String) {
    let mut buffer = [0u16; 8];
    // SAFETY: `state` is the 256 bytes that the call reads and `buffer` is as long as it is told; the handle is one of the session's list, and the call changes nothing (bit 2 of the flags keeps the thread's dead key).
    let length = unsafe { ToUnicodeEx(vkey, scan, state.as_ptr(), buffer.as_mut_ptr(), buffer.len() as i32, flags, handle) };
    let used = (length.unsigned_abs() as usize).min(buffer.len());
    (length, String::from_utf16_lossy(&buffer[..used]))
}

/// What GPUI makes of the translation of a press (`process_key`): the text that goes with it, whether the system prefers it to a chord, and whether it was a dead key.
struct Translated {
    key_char: Option<String>,
    prefers_text: bool,
    dead: bool,
}

fn process_key(handle: isize, vkey: u32, scan: u32, state: &[u8; 256]) -> Translated {
    let none = Translated { key_char: None, prefers_text: false, dead: false };
    let (length, text) = translate(handle, vkey, scan, state, KEEP_STATE);
    if length == 0 {
        return none;
    }
    let key_char = Some(text.clone()).filter(|text| text.chars().next().is_some_and(|c| !c.is_control()));
    if length < 0 {
        return Translated { key_char, prefers_text: true, dead: true };
    }
    if key_char.is_none() {
        return none;
    }
    let down = |key: usize| state[key] & 0x80 != 0;
    if !(down(VK_CONTROL) || down(VK_MENU) || down(VK_LWIN) || down(VK_RWIN)) {
        return Translated { key_char, prefers_text: false, dead: false };
    }
    // The system prefers the text where it is not what the key says by itself: the same key asked with Control, Alt and the Windows key let go of.
    let mut bare = *state;
    for key in [VK_CONTROL, VK_LCONTROL, VK_RCONTROL, VK_MENU, VK_LMENU, VK_RMENU, VK_LWIN, VK_RWIN] {
        bare[key] = 0;
    }
    let (bare_length, bare_text) = translate(handle, vkey, scan, &bare, KEEP_STATE);
    Translated { key_char, prefers_text: length != bare_length || text != bare_text, dead: false }
}

/// Whether GPUI spends Shift on the sign of a key (`need_to_convert_to_shifted_key`): the keys of the signs and the digits, and not the letters.
fn shift_is_spent(vkey: u32) -> bool {
    matches!(vkey, 0xC0 | 0xBD | 0xBB | 0xDB | 0xDC | 0xDD | 0xBA | 0xDE | 0xBC | 0xBE | 0xBF | 0xE2 | 0xDF | 0xC1) || (0x30..=0x39).contains(&vkey)
}

/// What GPUI names a key as (`get_keystroke_key`) and whether Shift is left on the press: none where the press makes no keystroke.
fn name_of(handle: isize, vkey: u32, scan: u32, shift: bool) -> Option<(String, bool)> {
    if shift && shift_is_spent(vkey) {
        let mut state = [0u8; 256];
        state[VK_SHIFT] = 0x80;
        let (length, text) = translate(handle, vkey, scan, &state, GPUI_NAME_FLAGS);
        let sign = match length {
            length if length > 0 => Some(text).filter(|text| text.chars().next().is_some_and(|c| !c.is_control())),
            length if length < 0 => Some(text),
            _ => None,
        };
        return sign.map(|sign| (sign, false));
    }
    // SAFETY: a question about a virtual key of a layout that the session has, with no pointer in it.
    let typed = unsafe { MapVirtualKeyExW(vkey, MAPVK_VK_TO_CHAR, handle) };
    if typed == 0 {
        return None;
    }
    char::from_u32(typed & 0xFFFF).map(|c| (c.to_ascii_lowercase().to_string(), shift))
}

/// One press of one key in one state, as GPUI is given it.
#[derive(Clone, Debug)]
pub(crate) struct Press {
    /// The legend of the key on a US keyboard (`POSITIONS`).
    pub(crate) legend: &'static str,
    pub(crate) held: Held,
    /// The key as GPUI names it, with the modifiers that are left of it (Shift is spent on a sign), and the text that the layout makes of it.
    pub(crate) keystroke: Keystroke,
    /// The word of the system that the text is what is meant (`prefer_character_input` of the event).
    pub(crate) text: bool,
    /// Whether the system answered with a dead key: an accent that waits for the letter after it.
    pub(crate) dead: bool,
}

impl Press {
    /// The event that the window is given for the press.
    pub(crate) fn event(&self) -> KeyDownEvent {
        KeyDownEvent { keystroke: self.keystroke.clone(), is_held: false, prefer_character_input: self.text }
    }

    /// The press as a chord is written: `alt-shift-w`, `ctrl-alt-q`.
    pub(crate) fn words(&self) -> String {
        words(&self.keystroke)
    }
}

/// A layout of the session with the presses that it makes of each key of the main block in each state.
pub(crate) struct Session {
    pub(crate) handle: isize,
    /// The name that the fixtures give the layout, for the layouts that they have.
    pub(crate) name: Option<&'static str>,
    /// The layout as the window reads it (`system::win::read_for`), which the twins of the chords are made from.
    pub(crate) layout: Layout,
    pub(crate) presses: Vec<Press>,
}

impl Session {
    /// The press of the key with this legend in the state with these words (`altgr`, `alt+shift`).
    pub(crate) fn press(&self, legend: &str, words: &str) -> Option<&Press> {
        self.presses.iter().find(|press| press.legend == legend && press.held.words == words)
    }

    /// What the session calls the layout in a line of a report.
    pub(crate) fn called(&self) -> String {
        format!("{} ({:#010x})", self.name.unwrap_or("a layout without a fixture"), (self.handle as u64 & 0xFFFF_FFFF) as u32)
    }
}

/// The layouts that the session has, sorted: `GetKeyboardLayoutList`, which loads and changes nothing.
fn session_layouts() -> Vec<isize> {
    // SAFETY: the first call is asked for the count alone; the second gets room for that many handles and says how many it wrote.
    let count = unsafe { GetKeyboardLayoutList(0, std::ptr::null_mut()) };
    let mut list = vec![0isize; count.max(0) as usize];
    // SAFETY: `list` has room for `count` handles.
    let got = unsafe { GetKeyboardLayoutList(count, list.as_mut_ptr()) };
    list.truncate(got.max(0) as usize);
    list.sort_unstable();
    list
}

/// The name that the fixtures give a layout of the session: by the id that Windows has for it (language and layout in one word), and the Dvorak one, which Windows numbers as it is loaded, by what its key of `q` types.
fn fixture_name(handle: isize, layout: &Layout) -> Option<&'static str> {
    static KNOWN: [(u32, &str); 8] = [
        (0x0409_0409, "US"),
        (0x0419_0419, "Russian"),
        (0x0422_0422, "Ukrainian"),
        (0x0407_0407, "German"),
        (0x040C_040C, "French"),
        (0x0408_0408, "Greek"),
        (0x040D_040D, "Hebrew"),
        (0x0415_0415, "Polish"),
    ];
    let id = (handle as u64 & 0xFFFF_FFFF) as u32;
    if let Some((_, name)) = KNOWN.iter().find(|(known, _)| *known == id) {
        return Some(*name);
    }
    let q = POSITIONS.iter().position(|(_, legend)| *legend == "q")?;
    (id & 0xFFFF == 0x0409 && layout.delivered(q, Mods::NONE).key == "'").then_some("Dvorak")
}

/// The presses that a layout makes of the keys of the main block, in each of `STATES`.
fn presses_of(handle: isize) -> Vec<Press> {
    let mut all = Vec::new();
    for (&(_, legend), scan) in POSITIONS.iter().zip(SCAN_CODES) {
        // SAFETY: a question about a scan code of a layout that the session has, with no pointer in it.
        let vkey = unsafe { MapVirtualKeyExW(scan, MAPVK_VSC_TO_VK_EX, handle) };
        if vkey == 0 {
            continue;
        }
        for held in STATES {
            let Some((key, shift)) = name_of(handle, vkey, scan, held.shift) else { continue };
            let translated = process_key(handle, vkey, scan, &state_of(held));
            let modifiers = Modifiers { control: held.control, alt: held.alt, shift, platform: false, function: false };
            all.push(Press { legend, held, keystroke: Keystroke { modifiers, key, key_char: translated.key_char }, text: translated.prefers_text, dead: translated.dead });
        }
    }
    all
}

/// Every layout of the session, read now.
fn read_session() -> Vec<Session> {
    session_layouts()
        .into_iter()
        .filter_map(|handle| {
            let layout = super::system::read_handle(handle)?;
            let name = fixture_name(handle, &layout);
            Some(Session { handle, name, layout, presses: presses_of(handle) })
        })
        .collect()
}

/// The layouts of the session, read once for all the tests.
pub(crate) fn session() -> &'static [Session] {
    static SESSION: OnceLock<Vec<Session>> = OnceLock::new();
    SESSION.get_or_init(read_session)
}

/// The layout of the session that the fixtures call `who`, where the session has it.
pub(crate) fn named(who: &str) -> Option<&'static Session> {
    session().iter().find(|session| session.name == Some(who))
}

/// The layouts of the session that type something with AltGr (a character with Control and Alt held together).
pub(crate) fn altgr_layouts() -> Vec<&'static Session> {
    session().iter().filter(|session| session.presses.iter().any(|press| press.held.control && press.held.alt && press.keystroke.key_char.is_some())).collect()
}

/// The lines of a report that the layouts of the session left out of a check, one for each layout of the fixtures that it has not: told on the error output, so that a run that was told to show it says it.
pub(crate) fn say_what_is_missing(check: &str) {
    for (who, _, _) in fixtures() {
        if named(who).is_none() {
            eprintln!("SKIPPED: the session has no {who} layout, so {check} is not asked of it");
        }
    }
}

#[test]
fn the_session_is_read_with_no_layout_loaded_unloaded_or_switched_to_and_no_key_is_pressed() {
    // SAFETY: a question about the layout of this thread, with no pointer in it.
    let before = unsafe { GetKeyboardLayout(0) };
    let read = read_session();
    // SAFETY: as above.
    let after = unsafe { GetKeyboardLayout(0) };
    assert_eq!(before, after, "the layout of this thread is the one it was");
    assert!(!read.is_empty(), "the session has layouts to ask about");
    for session in &read {
        eprintln!("SESSION: {}: {} presses asked", session.called(), session.presses.len());
        assert!(!session.presses.is_empty(), "{}: no key of the main block has a virtual key on it", session.called());
    }
    // What this file calls of the system is the three questions above and `GetKeyboardLayout`: it names no function that loads, unloads or switches a layout, sets a hook, sends a key or changes the keyboard's state.
    // The names are put together here, so that the check does not find itself.
    let source = crate::testkit::tree::read("src/keymap/windows_session_presses_tests.rs");
    for (head, tail) in [
        ("Load", "KeyboardLayout"),
        ("Unload", "KeyboardLayout"),
        ("Activate", "KeyboardLayout"),
        ("SetWindows", "HookEx"),
        ("Send", "Input"),
        ("keybd", "_event"),
        ("SetKeyboard", "State"),
        ("Register", "HotKey"),
        ("Post", "Message"),
    ] {
        let name = format!("{head}{tail}");
        assert!(!source.contains(&name), "this file must not call {name}: it asks, and changes nothing");
    }
}

#[test]
fn the_layouts_of_the_session_that_the_fixtures_have_type_what_the_fixtures_say() {
    let mut compared = 0;
    for (who, _, fixture) in fixtures() {
        let Some(live) = named(who) else { continue };
        for (place, (_, legend)) in POSITIONS.iter().enumerate() {
            for (shift, alt) in [(false, false), (true, false), (false, true), (true, true)] {
                let held = Mods { shift, alt, ..Mods::NONE };
                assert_eq!(live.layout.delivered(place, held), fixture.delivered(place, held), "{who}: the key of {legend} with Shift {shift} and Alt {alt}");
            }
        }
        compared += 1;
    }
    say_what_is_missing("its fixture is compared with it");
    eprintln!("COMPARED: {compared} layouts of the session with their fixtures");
    assert!(compared > 0, "the session has none of the layouts of the fixtures");
}

#[test]
fn the_name_of_a_key_that_a_press_arrives_as_is_the_one_that_the_model_gives_it() {
    // The press as GPUI names it (here, from the system's own answers) and the press as `Layout::delivered` says it: the model that the twins of the chords are made from.
    let mut compared = 0;
    for session in session() {
        for (place, (_, legend)) in POSITIONS.iter().enumerate() {
            for press in session.presses.iter().filter(|press| press.legend == *legend) {
                let arrived = session.layout.delivered(place, Mods { ctrl: press.held.control, alt: press.held.alt, shift: press.held.shift, cmd: false });
                let keystroke = &press.keystroke;
                assert_eq!(
                    (arrived.key.as_str(), arrived.mods.ctrl, arrived.mods.alt, arrived.mods.shift),
                    (keystroke.key.as_str(), keystroke.modifiers.control, keystroke.modifiers.alt, keystroke.modifiers.shift),
                    "{}: the key of {legend} with {}",
                    session.called(),
                    press.held.words
                );
                compared += 1;
            }
        }
    }
    eprintln!("COMPARED: {compared} presses named by the system and by the model");
    assert!(compared > 0);
}

#[test]
fn altgr_is_control_and_alt_with_the_character_that_the_layout_types_and_the_word_that_it_is_text() {
    let with_altgr = altgr_layouts();
    if with_altgr.is_empty() {
        eprintln!("BLOCKED: no layout of this session types with AltGr: nothing is said of it, and none of this is a physical keyboard's");
        return;
    }
    for session in session() {
        let mut typed = 0;
        for press in session.presses.iter().filter(|press| press.held.control && press.held.alt) {
            if let Some(text) = &press.keystroke.key_char {
                typed += 1;
                assert!(press.text, "{}: AltGr and {} types {text:?} and the system does not say that it is text", session.called(), press.legend);
                assert!(text.chars().any(|c| !c.is_control() && !c.is_whitespace()), "{}: AltGr and {} types {text:?}, which is no sign of a person's", session.called(), press.legend);
                assert!(press.keystroke.modifiers.control && press.keystroke.modifiers.alt && !press.keystroke.modifiers.platform, "{}: AltGr arrives as Control and Alt", session.called());
            } else {
                assert!(!press.text, "{}: Control and Alt with {} types nothing and the system says it is text", session.called(), press.legend);
            }
        }
        // The left Alt with Control is the same press as AltGr, with Shift or without it.
        for press in session.presses.iter().filter(|press| press.held.words == "altgr" || press.held.words == "altgr+shift") {
            let same = if press.held.shift { "ctrl+alt+shift" } else { "ctrl+alt" };
            let left = session.press(press.legend, same).expect("the left Alt with Control is asked as AltGr is");
            assert_eq!((&press.keystroke, press.text, press.dead), (&left.keystroke, left.text, left.dead), "{}: AltGr and the left Alt with Control with {}", session.called(), press.legend);
        }
        eprintln!("ALTGR: {}: {typed} presses with Control and Alt type a character", session.called());
    }
    // The presses that the tests of the panes and the fields make by hand are the ones that Windows makes: the `@`, `€`, `{` and `[` of a German keyboard, the `ł` of a Polish one.
    for (who, legend, typed) in [("German", "q", "@"), ("German", "e", "\u{20ac}"), ("German", "7", "{"), ("German", "8", "["), ("Polish", "l", "\u{142}")] {
        let Some(session) = named(who) else { continue };
        let press = session.press(legend, "altgr").expect("AltGr with the key");
        assert_eq!((press.keystroke.key.as_str(), press.keystroke.key_char.as_deref(), press.text), (legend, Some(typed), true), "{who}: AltGr and {legend}");
        assert_eq!(press.words(), format!("ctrl-alt-{legend}"));
    }
    say_what_is_missing("the AltGr presses of the hand-made tests are held to it");
}

#[test]
fn the_dead_keys_of_the_session_are_the_dead_keys_of_the_fixtures_with_nothing_held_with_shift_and_with_alt() {
    let mut compared = 0;
    for session in session() {
        let Some(who) = session.name else { continue };
        for press in &session.presses {
            // With Control alone no key is dead; with Control and Alt (AltGr) a few keys are, with no Shift and none with it; with nothing, Shift, Alt, or Alt and Shift, the keys of the table are,
            // and Alt changes nothing of that.
            let mark = if press.held.control && press.held.alt {
                dead_mark_under_altgr(who, press.legend).filter(|_| !press.held.shift)
            } else if press.held.control {
                None
            } else {
                dead_mark(who, press.legend, press.held.shift)
            };
            let heard = press.dead.then_some(press.keystroke.key_char.as_deref());
            assert_eq!(heard, mark.map(Some), "{who}: the key of {} with {}", press.legend, press.held.words);
            if press.dead {
                assert!(press.text, "{who}: the dead key of {} with {} is called text", press.legend, press.held.words);
                assert_eq!(press.event().prefer_character_input, press.text);
            }
            compared += 1;
        }
    }
    say_what_is_missing("its dead keys are compared with the table");
    eprintln!("COMPARED: {compared} presses with the table of dead keys ({} dead keys, {} under AltGr)", DEAD.len(), DEAD_UNDER_ALTGR.len());
    assert!(compared > 0);
}

#[test]
fn alt_with_a_key_says_what_the_key_says_by_itself_on_every_layout_of_the_session() {
    let mut compared = 0;
    for session in session() {
        for (bare, with_alt) in [("plain", "alt"), ("shift", "alt+shift")] {
            for press in session.presses.iter().filter(|press| press.held.words == bare) {
                let Some(other) = session.press(press.legend, with_alt) else { panic!("{}: {} with {bare} has no press with {with_alt}", session.called(), press.legend) };
                assert_eq!(
                    (&press.keystroke.key, &press.keystroke.key_char, press.text, press.dead),
                    (&other.keystroke.key, &other.keystroke.key_char, other.text, other.dead),
                    "{}: {} with {bare} and with {with_alt}",
                    session.called(),
                    press.legend
                );
                compared += 1;
            }
        }
    }
    eprintln!("COMPARED: {compared} presses with and without Alt");
    assert!(compared > 0);
}

/// The presses that Windows calls text with Control and no Alt, and the dead keys with neither: the four that Hebrew makes (the direction marks of Control with the keys of the US brackets, and of Control and Shift with the 3 and 4).
const CONTROL_TEXT: [&str; 4] = ["Hebrew: 3 with ctrl+shift", "Hebrew: 4 with ctrl+shift", "Hebrew: [ with ctrl", "Hebrew: ] with ctrl"];

#[test]
fn the_presses_that_the_system_calls_text_are_altgr_the_dead_keys_and_four_of_hebrews_with_control() {
    let mut odd = Vec::new();
    let mut texts = 0;
    for session in session() {
        let Some(who) = session.name else {
            eprintln!("SKIPPED: {} has no fixture, so what it calls text is not held to the table", session.called());
            continue;
        };
        for press in session.presses.iter().filter(|press| press.text) {
            texts += 1;
            let altgr = press.held.control && press.held.alt;
            let dead_without_control = press.dead && !press.held.control;
            if !altgr && !dead_without_control {
                odd.push(format!("{who}: {} with {}", press.legend, press.held.words));
            }
        }
    }
    odd.sort();
    let told: Vec<String> = CONTROL_TEXT.iter().map(|row| row.to_string()).filter(|row| named(row.split(':').next().unwrap_or_default()).is_some()).collect();
    assert_eq!(odd, told, "the presses that are text and are neither AltGr's nor a dead key's");
    eprintln!("TEXT: {texts} presses of the session layouts are called text by the system");
    assert!(texts > 0);
}

/// Whether a layout of the session is an input method (an IME) and no keyboard: the system gives such a layout a handle whose first digit is E.
fn is_an_input_method(handle: isize) -> bool {
    (handle as u64 & 0xFFFF_FFFF) >> 28 == 0xE
}

#[test]
fn the_session_says_whether_it_has_an_input_method_among_its_layouts() {
    let methods = session_layouts().into_iter().filter(|handle| is_an_input_method(*handle)).count();
    if methods == 0 {
        eprintln!("BLOCKED: no input method (an IME) is among the layouts of this session: how a pane or a field takes the composition of one is not asked of the system here, and none of this is a person's typing");
    } else {
        eprintln!("IME: {methods} layouts of this session are input methods; they are read here as keyboards, which they are not, and no composition is asked of them");
    }
}
