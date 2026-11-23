//! The window's keys while the page has the keyboard (row 22 of the plan for the Windows page): the keys that are the window's or the browser's, and not the page's, are taken before the page has them.
//!
//! The page's widget window is a window of its own, and the keyboard is in it once the page has it (`keys`), so the window's own key handling hears nothing of what is typed there. The web view tells the host of each key
//! first (`AcceleratorKeyPressed`, which `web` follows) and lets it say that the key is handled, which keeps it from the page. This file is the decision and the name of the key, with no handler and no window (it names the
//! toolkit's `Modifiers`, which is plain data, to ask the keymap's own questions): a key comes as numbers (`Press`) and is the page's or is taken (`Verdict`). What is taken is told to the window as an event (`Event::Act` for the browser's own keys, `Event::Chord` for any other chord of the window's) and the window
//! runs it.
//!
//! Whose a key is. The browser's own keys are `model::route`'s, with Control as the secondary modifier of a PC: `Ctrl+L` the address, `Ctrl+R` reload, `Ctrl+F` find, `Ctrl+=` and `Ctrl+-` and `Ctrl+0` the size of the page, `Ctrl+.`
//! back to the terminal. Of the rest, the window's are the chords that it binds on a PC in the contexts of a pane (`keymap::windows`: the table's chords, or the ones that a person's file gives, and the keys that stand for a chord
//! on the layout in use, `Layout::twins_of`). Every other key is the page's, so what a site binds (`Ctrl+K`), the editing of its fields (`Ctrl+C`, `Ctrl+Z`), what AltGr types and every key that an input method took (`text`) reach it, and the window's `Ctrl+Shift+T` and
//! `Alt+Left` do not. A chord that is the system's (`Alt+F4`, `Alt+Space`, a key with the Windows key held) is never taken. A key that was taken when it went down is taken when it comes up, so that the page never hears half
//! of a press.
//!
//! The key is named as the toolkit names one that reaches the window by itself (its keyboard on Windows): a letter by its virtual key, in small letters, whatever the layout types there (so `Ctrl+Shift+T` is `t` on a Russian
//! keyboard too), a named key by its name, and a digit or a sign by the layout in use (`Layout::delivered`), which spends Shift on a sign that has a shifted one (`Ctrl+Shift+]` is `ctrl-}` on a US keyboard and `ctrl-Ъ` on a Russian one).

use super::super::Event;
use super::super::model::{self, Act, Chord, Route, Stroke};
use crate::config::KeysConfig;
use crate::keymap::chord::{Chord as Typed, Mods};
use crate::keymap::layout::{Layout, SCAN_CODES};
use crate::keymap::table;
use crate::keymap::windows::{arrives_as, chords_in, left_to_the_system_as};
use gpui_kit::Modifiers;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT};

/// The modifiers that are held while a key goes down or up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Held {
    pub(super) ctrl: bool,
    pub(super) alt: bool,
    pub(super) shift: bool,
    /// The Windows key, either of them: the system's, which no chord of the window has.
    pub(super) win: bool,
}

/// The modifiers that are held now, as the system says them of the key that is being handled: `menu_down` is what the web view says of the Alt key for this very event, which counts where the state does not (a key that is
/// pressed with Alt is a system key, and the system's state may not have it yet).
pub(super) fn held_now(menu_down: bool) -> Held {
    // SAFETY: a question about the state of the keyboard, with no pointer in it.
    let down = |key: VIRTUAL_KEY| unsafe { GetKeyState(i32::from(key.0)) } < 0;
    Held { ctrl: down(VK_CONTROL), alt: menu_down || down(VK_MENU), shift: down(VK_SHIFT), win: down(VK_LWIN) || down(VK_RWIN) }
}

/// One key event of the page, in the numbers that the web view gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Press {
    /// The virtual key.
    pub(super) vkey: u16,
    /// The scan code: where the key is on the keyboard, which the layout in use turns into what the key types.
    pub(super) scan: u32,
    /// Whether the key is one of the extended block (the arrows of the block between the letters and the pad, the right Control and Alt): none of them types a sign.
    pub(super) extended: bool,
    pub(super) held: Held,
    /// Whether the key went down, and not up.
    pub(super) down: bool,
    /// Whether the key was down already: a key that is held repeats.
    pub(super) repeat: bool,
}

/// What is done with a key of the page.
#[derive(Debug, PartialEq)]
pub(super) enum Verdict {
    /// The page's: it is not handled, and the page hears it.
    Page,
    /// The window's: the page does not hear it. The event is what the window is told to do; none for a key that comes up, and for a repeat of a key that is done once.
    Taken(Option<Event>),
}

/// The keys that were taken when they went down: each is taken again when it comes up.
#[derive(Default)]
pub(super) struct Chords {
    down: Vec<u16>,
}

impl Chords {
    /// Whose `press` is, by the layout in use and the chords that the window binds now.
    pub(super) fn judge(&mut self, press: &Press) -> Verdict {
        self.judge_with(press, &|| crate::keymap::system::read_windows(), &|arrived, layout| bound(arrived, layout, &crate::keymap::live::keys()))
    }

    /// `judge` over the layout and the chords that are given: `layout` is asked only for a key that is named by it (a digit or a sign with Control or Alt held), so what is typed costs the system no question.
    fn judge_with(&mut self, press: &Press, layout: &dyn Fn() -> Option<Layout>, binds: &dyn Fn(&Typed, Option<&Layout>) -> bool) -> Verdict {
        if !press.down {
            return match self.down.iter().position(|vkey| *vkey == press.vkey) {
                Some(at) => {
                    self.down.remove(at);
                    Verdict::Taken(None)
                }
                None => Verdict::Page,
            };
        }
        let layout = if wants_layout(press) { layout() } else { None };
        match decide(press, layout.as_ref(), binds) {
            Some(event) => {
                if !self.down.contains(&press.vkey) {
                    self.down.push(press.vkey);
                }
                Verdict::Taken((!press.repeat || repeats(&event)).then_some(event))
            }
            None => {
                // A key that goes down to the page is no longer the window's, whatever was left of an earlier press that never came up (the keyboard was taken elsewhere).
                self.down.retain(|vkey| *vkey != press.vkey);
                Verdict::Page
            }
        }
    }
}

/// Whether a key that is held does what it does again on each repeat: the size of the page and the window's own chords (a held `Ctrl+Tab` goes through the tabs), and not the address, reload, find and the way out.
fn repeats(event: &Event) -> bool {
    matches!(event, Event::Chord(_) | Event::Act(Act::ZoomIn | Act::ZoomOut))
}

/// The contexts of the table that a pane has the keyboard in: the ones that work wherever the keyboard is (`""`) and the workspace's.
const PANE_CONTEXTS: [&str; 2] = ["", "Workspace"];

/// Whether the window binds `arrived`, a chord as a press arrives: a chord that a command has in the contexts of a pane on a PC (the person's own where the file gives one: `chords_in`), or the chord that stands for one on
/// the layout in use.
fn bound(arrived: &Typed, layout: Option<&Layout>, keys: &KeysConfig) -> bool {
    table::all().iter().any(|row| {
        row.contexts().filter(|context| PANE_CONTEXTS.contains(context)).any(|context| {
            chords_in(row, context, keys).iter().filter_map(|word| Typed::parse(word)).any(|chord| chord == *arrived || layout.is_some_and(|layout| layout.twins_of(&chord).contains(arrived)))
        })
    })
}

/// What the window does with a key that went down, if it is the window's or the browser's. Only the browser's own keys are `route`'s answer: its other two (the page's, the window's) are a Mac's, where every chord of the window has
/// Command and a bare key or one with Shift is typing. On a PC the window's chords are Alt's and Control with Shift's (and `f6`), so the window's are the ones that the table binds, and what is typed or edited is the page's because
/// the table binds none of it (copy, paste, undo, the arrows). The three chords of the table that are on a key that a field edits with (`Ctrl+Shift+X`, `Ctrl+Shift+Up` and `Down`) are the window's, as the table has them.
fn decide(press: &Press, layout: Option<&Layout>, binds: &dyn Fn(&Typed, Option<&Layout>) -> bool) -> Option<Event> {
    // The Windows key is the system's: no chord of the window has it, and no page is given it.
    if press.held.win {
        return None;
    }
    let stroke = stroke_of(press, layout)?;
    let held = Modifiers { control: stroke.ctrl, alt: stroke.alt, shift: stroke.shift, ..Modifiers::default() };
    if left_to_the_system_as(true, &stroke.key, &held) {
        return None;
    }
    // The full stop as the table writes it, whichever key types it on this layout (`ю` is at its place on a Russian one): the browser's way out is on both.
    let sign = if arrives_as(true, layout, ".", &stroke.key, &held) { "." } else { stroke.key.as_str() };
    let chord = Chord { key: sign, secondary: stroke.ctrl, ctrl: false, alt: stroke.alt, shift: stroke.shift };
    if let Route::Browser(act) = model::route(&chord, true) {
        return Some(Event::Act(act));
    }
    let arrived = Typed::new(Mods { ctrl: stroke.ctrl, alt: stroke.alt, shift: stroke.shift, cmd: false }, &stroke.key);
    binds(&arrived, layout).then_some(Event::Chord(stroke))
}

/// The keys that have a name, as the toolkit names them: the same for every layout.
const NAMED: [(u16, &str); 18] = [
    (0x08, "backspace"),
    (0x09, "tab"),
    (0x0D, "enter"),
    (0x1B, "escape"),
    (0x20, "space"),
    (0x21, "pageup"),
    (0x22, "pagedown"),
    (0x23, "end"),
    (0x24, "home"),
    (0x25, "left"),
    (0x26, "up"),
    (0x27, "right"),
    (0x28, "down"),
    (0x2D, "insert"),
    (0x2E, "delete"),
    (0x5D, "menu"),
    (0xA6, "back"),
    (0xA7, "forward"),
];

/// The name of a key that is the same on every layout: a letter (in small letters, by its virtual key), a named key, a function key, and a key of the numeric pad.
fn fixed(vkey: u16) -> Option<String> {
    match vkey {
        0x41..=0x5A => Some(char::from(vkey as u8).to_ascii_lowercase().to_string()),
        0x60..=0x69 => Some(char::from(b'0' + (vkey - 0x60) as u8).to_string()),
        0x6A => Some("*".to_string()),
        0x6B => Some("+".to_string()),
        0x6D => Some("-".to_string()),
        0x6F => Some("/".to_string()),
        0x70..=0x87 => Some(format!("f{}", vkey - 0x6F)),
        _ => NAMED.iter().find(|(known, _)| *known == vkey).map(|(_, name)| name.to_string()),
    }
}

/// Whether the virtual key is an input method's: the key that it composes with (`VK_PROCESSKEY`), a character that is typed as a key (`VK_PACKET`: a touch keyboard, the emoji panel, a program's `SendInput` of text) and the
/// keys that switch its mode (`VK_HANGUL` or `VK_KANA` to `VK_MODECHANGE`, but Escape, which is between them). The scan code of such a press is the physical key's (or the character's, for `VK_PACKET`), so it would be named as
/// the key that is there, and be a chord of the window that keeps the key from the input method that took it (THE IME RULE, `text`).
fn of_an_input_method(vkey: u16) -> bool {
    matches!(vkey, 0x15..=0x1A | 0x1C..=0x1F | 0xE5 | 0xE7)
}

/// Whether the key is named by the layout in use, and so the layout is read for it: a digit or a sign. Only one with Control or Alt held can be a chord of the window; a bare one or one with Shift is typing. A key of an input
/// method has no name of the layout's, and the layout is not read for it.
fn wants_layout(press: &Press) -> bool {
    (press.held.ctrl || press.held.alt) && fixed(press.vkey).is_none() && !of_an_input_method(press.vkey)
}

/// The key as the toolkit names it with the modifiers that are held, where it has one: none for a modifier by itself, a key that an input method took (`of_an_input_method`: whatever is held and wherever the key is, it is the
/// page's) and a sign when no layout is told.
fn stroke_of(press: &Press, layout: Option<&Layout>) -> Option<Stroke> {
    if of_an_input_method(press.vkey) {
        return None;
    }
    let Held { ctrl, alt, shift, .. } = press.held;
    let (key, shift) = match fixed(press.vkey) {
        Some(key) => (key, shift),
        None => by_layout(press, layout)?,
    };
    Some(Stroke { key, ctrl, alt, shift })
}

/// What the layout in use makes of a key that is a digit or a sign, and whether Shift is still held for it: the key is found by its scan code (where it is on the keyboard), and what it types is what a press arrives as
/// (`Layout::delivered`: Shift is spent on a sign that has a shifted one).
fn by_layout(press: &Press, layout: Option<&Layout>) -> Option<(String, bool)> {
    let layout = layout.filter(|_| !press.extended)?;
    let place = SCAN_CODES.iter().position(|scan| *scan == press.scan)?;
    let arrives = layout.delivered(place, Mods { ctrl: press.held.ctrl, alt: press.held.alt, shift: press.held.shift, cmd: false });
    (!arrives.key.is_empty()).then_some((arrives.key, arrives.mods.shift))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keymap::win_layout_fixtures_tests::layouts;
    use std::cell::Cell;

    const NONE: Held = Held { ctrl: false, alt: false, shift: false, win: false };
    const CTRL: Held = Held { ctrl: true, ..NONE };
    const ALT: Held = Held { alt: true, ..NONE };
    const SHIFT: Held = Held { shift: true, ..NONE };
    const CTRL_SHIFT: Held = Held { ctrl: true, shift: true, ..NONE };
    const ALT_SHIFT: Held = Held { alt: true, shift: true, ..NONE };

    /// The layout of a fixture, by the name that the fixtures have for it.
    fn layout_named(name: &str) -> Layout {
        layouts().into_iter().find(|(known, _, _)| *known == name).expect("a fixture of that name").2
    }

    fn down(vkey: u16, scan: u32, held: Held) -> Press {
        Press { vkey, scan, extended: false, held, down: true, repeat: false }
    }

    /// A letter's key: named by its virtual key, so no scan code is wanted.
    fn letter(letter: char, held: Held) -> Press {
        down(u16::from(letter.to_ascii_uppercase() as u8), 0, held)
    }

    /// A key of a main block that is a digit or a sign: its virtual key and its scan code, by the legend that a US keyboard has on it.
    fn sign(legend: &str, held: Held) -> Press {
        let at = crate::keymap::layout::POSITIONS.iter().position(|(_, known)| *known == legend).expect("a key of the main block");
        let vkey = match legend {
            "-" => 0xBD,
            "=" => 0xBB,
            "[" => 0xDB,
            "]" => 0xDD,
            "\\" => 0xDC,
            ";" => 0xBA,
            "'" => 0xDE,
            "," => 0xBC,
            "." => 0xBE,
            "/" => 0xBF,
            "`" => 0xC0,
            digit => u16::from(digit.as_bytes()[0]),
        };
        down(vkey, SCAN_CODES[at], held)
    }

    /// Whose `press` is, over the layout of the fixture that is named (none: the system tells none), with the chords that the table binds on a PC.
    fn judged(press: &Press, layout: Option<&str>) -> Verdict {
        Chords::default().judge_with(press, &|| layout.map(layout_named), &|arrived, layout| bound(arrived, layout, &KeysConfig::default()))
    }

    fn chord(key: &str, ctrl: bool, alt: bool, shift: bool) -> Verdict {
        Verdict::Taken(Some(Event::Chord(Stroke { key: key.to_string(), ctrl, alt, shift })))
    }

    fn act(act: Act) -> Verdict {
        Verdict::Taken(Some(Event::Act(act)))
    }

    #[test]
    fn a_key_is_the_windows_where_the_window_binds_it_and_the_pages_everywhere_else() {
        for (press, taken) in [
            (letter('t', CTRL_SHIFT), true),
            (letter('n', ALT_SHIFT), true),
            (letter('d', CTRL_SHIFT), true),
            (down(0x75, 0, NONE), true),
            (down(0x75, 0, SHIFT), true),
            (down(0x25, 0, ALT), true),
            (down(0x09, 0, CTRL), true),
            (down(0x09, 0, CTRL_SHIFT), true),
            (down(0x22, 0, CTRL), true),
            (down(0x5D, 0, NONE), true),
            (letter('x', CTRL_SHIFT), true),
            (down(0x26, 0, CTRL_SHIFT), true),
            (down(0x28, 0, CTRL_SHIFT), true),
            (down(0x26, 0, CTRL), false),
            (down(0x25, 0, CTRL), false),
            (down(0x25, 0, CTRL_SHIFT), false),
            (down(0x08, 0, CTRL), false),
            (letter('y', CTRL), false),
            (letter('k', CTRL), false),
            (letter('c', CTRL), false),
            (letter('v', CTRL), false),
            (letter('z', CTRL), false),
            (letter('w', CTRL), false),
            (letter('t', CTRL), false),
            (letter('c', CTRL_SHIFT), false),
            (letter('a', NONE), false),
            (letter('a', SHIFT), false),
            (down(0x1B, 0, NONE), false),
            (down(0x0D, 0, NONE), false),
            (down(0x09, 0, NONE), false),
            (down(0x25, 0, NONE), false),
            (down(0x20, 0, NONE), false),
            (down(0x74, 0, NONE), false),
        ] {
            assert_eq!(matches!(judged(&press, None), Verdict::Taken(_)), taken, "{press:?}: taken is {taken}");
        }
    }

    #[test]
    fn the_chord_that_is_told_is_the_key_as_the_toolkit_names_it_with_the_modifiers_that_were_held() {
        assert_eq!(judged(&letter('t', CTRL_SHIFT), None), chord("t", true, false, true));
        assert_eq!(judged(&down(0x75, 0, NONE), None), chord("f6", false, false, false));
        assert_eq!(judged(&down(0x25, 0, ALT), None), chord("left", false, true, false));
        assert_eq!(judged(&down(0x09, 0, CTRL), None), chord("tab", true, false, false));
        assert_eq!(judged(&down(0x22, 0, CTRL), None), chord("pagedown", true, false, false));
    }

    #[test]
    fn the_browsers_own_keys_are_told_as_what_the_browser_does_and_not_as_chords() {
        for (press, done) in [
            (letter('l', CTRL), Act::Address),
            (letter('r', CTRL), Act::Reload),
            (letter('f', CTRL), Act::Find),
            (sign("0", CTRL), Act::ZoomReset),
            (sign("-", CTRL), Act::ZoomOut),
            (sign("=", CTRL), Act::ZoomIn),
            (sign("=", CTRL_SHIFT), Act::ZoomIn),
            (sign(".", CTRL), Act::ToTerminal),
            (down(0x6B, 0, CTRL), Act::ZoomIn),
            (down(0x6D, 0, CTRL), Act::ZoomOut),
        ] {
            assert_eq!(judged(&press, Some("US")), act(done), "{press:?}");
        }
        assert_eq!(judged(&letter('f', CTRL_SHIFT), Some("US")), chord("f", true, false, true), "Shift makes find the window's own search");
    }

    #[test]
    fn the_same_keys_are_the_windows_on_a_russian_keyboard() {
        // Letters are named by the virtual key, so the key that types `д` is `l`, and the browser's address is where it is on every keyboard.
        assert_eq!(judged(&letter('l', CTRL), Some("Russian")), act(Act::Address));
        assert_eq!(judged(&letter('t', CTRL_SHIFT), Some("Russian")), chord("t", true, false, true));
        assert_eq!(judged(&letter('n', ALT_SHIFT), Some("Russian")), chord("n", false, true, true));
        // The key at the place of the full stop types `ю` there, and the key that types a full stop is the next; the way out is on both.
        assert_eq!(judged(&sign(".", CTRL), Some("Russian")), act(Act::ToTerminal));
        assert_eq!(judged(&sign("/", CTRL), Some("Russian")), act(Act::ToTerminal));
        // The key of `]` types `ъ` and with Shift arrives as `ctrl-Ъ`, which the next pane has on this layout; on a US keyboard it arrives as `ctrl-}`.
        assert_eq!(judged(&sign("]", CTRL_SHIFT), Some("Russian")), chord("Ъ", true, false, false));
        assert_eq!(judged(&sign("]", CTRL_SHIFT), Some("US")), chord("}", true, false, false));
        assert_eq!(judged(&sign("[", CTRL_SHIFT), Some("US")), chord("{", true, false, false));
        // The size of the page: the keys of `=`, `-` and `0` type the same there.
        assert_eq!(judged(&sign("=", CTRL), Some("Russian")), act(Act::ZoomIn));
        assert_eq!(judged(&sign("-", CTRL), Some("Russian")), act(Act::ZoomOut));
        assert_eq!(judged(&sign("0", CTRL), Some("Russian")), act(Act::ZoomReset));
        // Digits: the tabs by number.
        assert_eq!(judged(&sign("1", CTRL), Some("Russian")), chord("1", true, false, false));
        assert_eq!(judged(&sign("9", CTRL), Some("US")), chord("9", true, false, false));
        // The key of `;` types `ж` there and is the window's `Ctrl+;` all the same; the key of `'` (`э`) has no chord of the window, and neither has a letter's own or what AltGr types.
        assert_eq!(judged(&sign(";", CTRL), Some("Russian")), chord("ж", true, false, false));
        assert_eq!(judged(&sign("'", CTRL), Some("Russian")), Verdict::Page);
        assert_eq!(judged(&letter('q', CTRL), Some("Russian")), Verdict::Page);
        assert_eq!(judged(&letter('q', Held { ctrl: true, alt: true, ..NONE }), Some("Russian")), Verdict::Page);
    }

    #[test]
    fn a_sign_with_no_layout_told_is_the_pages_and_so_is_one_that_no_key_has() {
        assert_eq!(judged(&sign("]", CTRL_SHIFT), None), Verdict::Page, "no layout, no name for the key");
        assert_eq!(judged(&sign("=", CTRL), None), Verdict::Page);
        let mut extended = sign("]", CTRL_SHIFT);
        extended.extended = true;
        assert_eq!(judged(&extended, Some("US")), Verdict::Page, "a key of the extended block types no sign");
        let mut nowhere = sign("]", CTRL_SHIFT);
        nowhere.scan = 0x7F;
        assert_eq!(judged(&nowhere, Some("US")), Verdict::Page, "a scan code that is no key of the main block");
    }

    #[test]
    fn what_is_the_systems_is_never_taken() {
        for press in [
            down(0x73, 0, ALT),
            down(0x20, 0, ALT),
            down(0x1B, 0, ALT),
            down(0x1B, 0, CTRL),
            letter('l', Held { win: true, ..NONE }),
            letter('t', Held { win: true, ctrl: true, shift: true, ..NONE }),
            down(0x25, 0, Held { win: true, alt: true, ..NONE }),
        ] {
            assert_eq!(judged(&press, Some("US")), Verdict::Page, "{press:?}");
        }
    }

    #[test]
    fn a_modifier_by_itself_and_a_key_made_of_another_are_the_pages() {
        for vkey in [0x10, 0x11, 0x12, 0xA0, 0xA2, 0xA4, 0x5B, 0x5C, 0x14, 0xE5, 0xE7] {
            for held in [NONE, CTRL, CTRL_SHIFT, ALT] {
                assert_eq!(judged(&down(vkey, 0x1D, held), Some("US")), Verdict::Page, "{vkey:#x} with {held:?}");
            }
        }
    }

    /// The scan code of the key of the main block that has `legend` on a US keyboard: where the key is, which an input method's key keeps (the virtual key of such a press is the input method's, and its scan code is the physical key's).
    fn scan_of(legend: &str) -> u32 {
        let at = crate::keymap::layout::POSITIONS.iter().position(|(_, known)| *known == legend).expect("a key of the main block");
        SCAN_CODES[at]
    }

    #[test]
    fn a_key_that_an_input_method_took_is_the_pages_whatever_is_held_and_wherever_the_key_is() {
        // The key itself: on the place of `T` with Control and Shift it is the window's new tab. The same press with the input method's virtual key (it composes with the key, or types a character, or switches its mode)
        // has the same scan code and the same modifiers, and is not the window's: named by the scan code it would keep from the input method a key that it took.
        assert_eq!(judged(&letter('t', CTRL_SHIFT), Some("US")), chord("t", true, false, true));
        for (vkey, what) in [
            (0xE5, "the key that an input method composes with"),
            (0xE7, "a character that is typed as a key"),
            (0x15, "the Kana or Hangul key"),
            (0x16, "the input method on"),
            (0x17, "the Junja key"),
            (0x18, "the Final key"),
            (0x19, "the Kanji or Hanja key"),
            (0x1A, "the input method off"),
            (0x1C, "the convert key"),
            (0x1D, "the non-convert key"),
            (0x1E, "the accept key"),
            (0x1F, "the mode change key"),
        ] {
            for held in [NONE, CTRL, ALT, SHIFT, CTRL_SHIFT, ALT_SHIFT] {
                for layout in [None, Some("US"), Some("Russian")] {
                    for legend in ["t", "]", "="] {
                        assert_eq!(judged(&down(vkey, scan_of(legend), held), layout), Verdict::Page, "{what} ({vkey:#x}) on the place of `{legend}` with {held:?}, over {layout:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_release_of_a_key_that_an_input_method_took_is_the_pages_too() {
        let mut chords = Chords::default();
        let mut press = down(0xE5, scan_of("t"), CTRL_SHIFT);
        assert_eq!(chords.judge_with(&press, &|| Some(layout_named("US")), &|arrived, layout| bound(arrived, layout, &KeysConfig::default())), Verdict::Page);
        press.down = false;
        assert_eq!(chords.judge_with(&press, &|| Some(layout_named("US")), &|arrived, layout| bound(arrived, layout, &KeysConfig::default())), Verdict::Page, "it was not taken when it went down, so it is not taken when it comes up");
    }

    #[test]
    fn a_dead_key_and_the_key_after_it_are_typing_and_the_pages_on_every_layout() {
        // A dead key is a key like any other to the web view: the system makes the character of the two in the page's own window. Bare, with Shift, and with AltGr (Control and Alt) none of them is a chord of the window.
        let altgr = Held { ctrl: true, alt: true, ..NONE };
        for legend in ["'", "`", "[", "]", ";", "=", "6"] {
            for held in [NONE, SHIFT, altgr] {
                for layout in [None, Some("US"), Some("Russian")] {
                    assert_eq!(judged(&sign(legend, held), layout), Verdict::Page, "the key of `{legend}` with {held:?}, over {layout:?}");
                }
            }
        }
        for held in [NONE, SHIFT, altgr] {
            assert_eq!(judged(&letter('e', held), Some("US")), Verdict::Page, "the letter after a dead key, with {held:?}");
        }
    }

    #[test]
    fn the_keys_that_have_a_name_are_named_as_the_toolkit_names_them_for_every_layout() {
        for (vkey, name) in [
            (0x08, "backspace"),
            (0x09, "tab"),
            (0x0D, "enter"),
            (0x1B, "escape"),
            (0x20, "space"),
            (0x21, "pageup"),
            (0x22, "pagedown"),
            (0x23, "end"),
            (0x24, "home"),
            (0x25, "left"),
            (0x26, "up"),
            (0x27, "right"),
            (0x28, "down"),
            (0x2D, "insert"),
            (0x2E, "delete"),
            (0x5D, "menu"),
            (0x70, "f1"),
            (0x75, "f6"),
            (0x79, "f10"),
            (0x7B, "f12"),
            (0x87, "f24"),
            (0x41, "a"),
            (0x5A, "z"),
            (0x60, "0"),
            (0x69, "9"),
            (0x6A, "*"),
            (0x6B, "+"),
            (0x6D, "-"),
            (0x6F, "/"),
        ] {
            for name_of in [None, Some(layout_named("Russian")), Some(layout_named("US"))] {
                let stroke = stroke_of(&down(vkey, 0, CTRL_SHIFT), name_of.as_ref()).expect("a key that has a name");
                assert_eq!(stroke, Stroke { key: name.to_string(), ctrl: true, alt: false, shift: true }, "{vkey:#x}");
            }
        }
    }

    #[test]
    fn a_sign_is_named_by_the_layout_and_shift_is_spent_on_a_sign_that_has_a_shifted_one() {
        let us = layout_named("US");
        let russian = layout_named("Russian");
        let stroke = |press: Press, layout: &Layout| stroke_of(&press, Some(layout)).map(|stroke| (stroke.key, stroke.shift));
        assert_eq!(stroke(sign("]", CTRL), &us), Some(("]".to_string(), false)));
        assert_eq!(stroke(sign("]", CTRL_SHIFT), &us), Some(("}".to_string(), false)), "Shift is spent");
        assert_eq!(stroke(sign("2", CTRL_SHIFT), &us), Some(("@".to_string(), false)));
        assert_eq!(stroke(sign(".", CTRL), &russian), Some(("ю".to_string(), false)));
        assert_eq!(stroke(sign("]", CTRL_SHIFT), &russian), Some(("Ъ".to_string(), false)));
        assert_eq!(stroke(sign("1", ALT), &russian), Some(("1".to_string(), false)));
    }

    #[test]
    fn a_key_that_went_down_as_the_windows_comes_up_as_the_windows_and_the_page_hears_no_half_of_a_press() {
        let bind = |arrived: &Typed, layout: Option<&Layout>| bound(arrived, layout, &KeysConfig::default());
        let mut chords = Chords::default();
        let mut judge = |press: Press| chords.judge_with(&press, &|| None, &bind);
        let (reload, new_tab) = (letter('r', CTRL), letter('t', CTRL_SHIFT));
        let up = |press: Press| Press { down: false, ..press };
        let again = |press: Press| Press { repeat: true, ..press };
        assert_eq!(judge(reload), act(Act::Reload));
        assert_eq!(judge(again(reload)), Verdict::Taken(None), "reload is done once for a key that is held");
        assert_eq!(judge(up(reload)), Verdict::Taken(None), "the page does not hear it come up");
        assert_eq!(judge(up(reload)), Verdict::Page, "a key that was not taken is the page's when it comes up");
        assert!(matches!(judge(new_tab), Verdict::Taken(Some(Event::Chord(_)))));
        assert!(matches!(judge(again(new_tab)), Verdict::Taken(Some(Event::Chord(_)))), "a chord of the window repeats, as it does for a key that reaches the window by itself");
        assert_eq!(judge(up(new_tab)), Verdict::Taken(None));
    }

    #[test]
    fn the_size_of_the_page_repeats_with_the_key_and_the_other_acts_do_not() {
        let us = layout_named("US");
        let mut chords = Chords::default();
        let mut judge = |press: Press| chords.judge_with(&press, &|| Some(us.clone()), &|arrived, layout| bound(arrived, layout, &KeysConfig::default()));
        let again = |press: Press| Press { repeat: true, ..press };
        let zoom_in = sign("=", CTRL);
        assert_eq!(judge(zoom_in), act(Act::ZoomIn));
        assert_eq!(judge(again(zoom_in)), act(Act::ZoomIn));
        assert_eq!(judge(again(sign("-", CTRL))), act(Act::ZoomOut));
        assert_eq!(judge(again(sign("0", CTRL))), Verdict::Taken(None));
        assert_eq!(judge(again(letter('l', CTRL))), Verdict::Taken(None));
        assert_eq!(judge(again(letter('f', CTRL))), Verdict::Taken(None));
    }

    #[test]
    fn a_key_that_was_left_down_by_a_keyboard_that_went_elsewhere_does_not_take_the_next_one_from_the_page() {
        let bind = |arrived: &Typed, layout: Option<&Layout>| bound(arrived, layout, &KeysConfig::default());
        let mut chords = Chords::default();
        let mut judge = |press: Press| chords.judge_with(&press, &|| None, &bind);
        assert!(matches!(judge(letter('t', CTRL_SHIFT)), Verdict::Taken(Some(_))));
        // The key never came up here. The person types a `t` in the page later: the page hears all of that press.
        assert_eq!(judge(letter('t', NONE)), Verdict::Page);
        assert_eq!(judge(Press { down: false, ..letter('t', NONE) }), Verdict::Page);
    }

    #[test]
    fn the_layout_is_read_only_for_a_digit_or_a_sign_that_has_control_or_alt_held() {
        let asked = Cell::new(0);
        let ask = || {
            asked.set(asked.get() + 1);
            None
        };
        let bind = |arrived: &Typed, layout: Option<&Layout>| bound(arrived, layout, &KeysConfig::default());
        let mut chords = Chords::default();
        for press in [letter('a', NONE), letter('a', CTRL), letter('t', CTRL_SHIFT), down(0x25, 0, ALT), sign("1", NONE), sign("1", SHIFT), sign("]", SHIFT), sign(".", NONE), down(0x75, 0, NONE), down(0x6B, 0, CTRL)] {
            chords.judge_with(&press, &ask, &bind);
        }
        assert_eq!(asked.get(), 0, "what is typed and what has a name costs the system no question");
        chords.judge_with(&sign("]", CTRL_SHIFT), &ask, &bind);
        chords.judge_with(&sign("1", ALT), &ask, &bind);
        assert_eq!(asked.get(), 2);
    }

    #[test]
    fn the_chords_that_a_person_gives_a_command_are_the_windows_and_the_ones_it_had_are_the_pages() {
        let mut keys = KeysConfig::default();
        keys.rows.insert("new-tab".to_string(), vec!["ctrl-shift-y".to_string()]);
        let arrives = |text: &str| Typed::parse(text).expect("a chord");
        assert!(bound(&arrives("ctrl-shift-y"), None, &keys), "the person's own chord");
        assert!(!bound(&arrives("ctrl-shift-t"), None, &keys), "the command has no longer the one that it had");
        assert!(bound(&arrives("ctrl-shift-t"), None, &KeysConfig::default()), "and has it where the file says nothing");
        assert!(bound(&arrives("alt-shift-n"), None, &keys), "a command that the file does not mention is as it was");
    }

    #[test]
    fn a_command_of_the_terminal_or_a_thread_only_is_no_chord_of_a_pane_and_the_page_keeps_its_key() {
        // `ctrl-up` is the terminal's previous prompt and a Thread's previous message; a pane of the page has neither.
        let arrives = |text: &str| Typed::parse(text).expect("a chord");
        assert!(!bound(&arrives("ctrl-up"), None, &KeysConfig::default()));
        assert!(!bound(&arrives("ctrl-shift-c"), None, &KeysConfig::default()));
        assert!(bound(&arrives("ctrl-shift-up"), None, &KeysConfig::default()), "the workspace's own key for the parked panes");
    }
}
