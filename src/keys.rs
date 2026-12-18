//! Keystrokes to the bytes a terminal program expects.
//!
//! Plain text is not handled here: it reaches the terminal through the input
//! method (`replace_text_in_range`), which is also what makes dead keys,
//! Cyrillic and CJK input work. This covers everything else: named keys,
//! control and meta combinations.

use crate::config::OptionKey;
use alacritty_terminal::term::TermMode;
use gpui_kit::{Keystroke, OperatingSystem};

/// What happened to a key. A program hears of more than presses only when it asked (the second flag of the kitty
/// keyboard protocol).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Press,
    /// The key is held, and the system repeats it.
    Repeat,
    Release,
}

/// The keys whose press the program was not told of as a key, for a program that hears of releases: the press went to the text, or the pane took it for itself, or the system kept it. What a pane leaves to the input method (an accent that waits for its letter, the
/// letter that it made, the space that ended one, what AltGr types, a letter of another alphabet) tells the program of no key, so the release of such a key is told of none either. The release says
/// what the key says once the layout is done with the press (an `a` for the `â`, a Space for the `^`, the `q` of an AltGr that was let go before the key), and told, it would be the release of a key
/// that the program never heard was pressed.
#[derive(Default)]
pub struct TextKeys(Vec<String>);

impl TextKeys {
    /// A press of `key`, or a repeat of it: it went to the text (`left_to_text`) or the program was told of it. What the last press said is what its release does, so a key that the program was told
    /// of is no longer one that was left to the text.
    pub fn pressed(&mut self, key: &str, left_to_text: bool) {
        let at = self.0.iter().position(|left| left == key);
        match (left_to_text, at) {
            (true, None) => self.0.push(key.to_string()),
            (false, Some(at)) => {
                self.0.swap_remove(at);
            }
            _ => {}
        }
    }

    /// Whether the release of `key` is that of a press that went to the text, and is left to it too. A release ends what the press began: the next press of the key says again what it is.
    pub fn released(&mut self, key: &str) -> bool {
        let Some(at) = self.0.iter().position(|left| left == key) else { return false };
        self.0.swap_remove(at);
        true
    }
}

/// The bytes for a key that was pressed, held or let go of, or `None` when it is plain text (or means nothing to a
/// terminal) and should take the input-method path. Which of the two ways a program is told is what it asked for: it
/// asks for the kitty protocol with `CSI > flags u`, and the screen knows (`mode`).
pub fn encode_event(ks: &Keystroke, mode: TermMode, option_as_meta: bool, event: Event) -> Option<Vec<u8>> {
    if mode.intersects(TermMode::KITTY_KEYBOARD_PROTOCOL) {
        return kitty(ks, mode, option_as_meta, event);
    }
    if event == Event::Release {
        return None;
    }
    legacy(ks, mode, option_as_meta)
}

/// The bytes that a key, named in the words of `cursio keys` (`ctrl-u`, `alt-b`, `f5`, `shift-tab`, one character), types into a pane whose screen
/// is in `mode`, for the `[keys]` entries that type a key (`keymap::send`, `build132`, b648); `None` when the words are no key. The words are read
/// from the one table that `cursio keys` types from (`control::key_bytes`, the arrows by the cursor-key mode as there). A pane whose program asked
/// for the kitty keyboard protocol is told by the terminal's own encoder as far as the flags it turned on go (`encode_event`), so a program that had
/// the escape codes told apart hears `ctrl-u` as `CSI 117;5 u` and not as the control character; where the encoder leaves a key to text (a plain
/// character) or the pane asked for nothing, the table's bytes are what is typed.
pub fn word_bytes(word: &str, mode: TermMode) -> Option<Vec<u8>> {
    let table = crate::control::key_bytes(word, mode.contains(TermMode::APP_CURSOR))?;
    if mode.intersects(TermMode::KITTY_KEYBOARD_PROTOCOL)
        && let Some(told) = Keystroke::parse_with_os(&gpui_word(word), if cfg!(target_os = "macos") { OperatingSystem::Mac } else { OperatingSystem::Linux }).ok().and_then(|ks| encode_event(&ks, mode, true, Event::Press))
    {
        return Some(told);
    }
    Some(table)
}

/// `word` as GPUI's `Keystroke::parse` reads a keystroke: the modifiers that `cursio keys` takes in front of a key (`ctrl-` or `c-`; `alt-`, `meta-`,
/// `opt-`, `a-` or `m-`) in GPUI's own words, and the names that GPUI spells another way spelled its way (`esc` is `escape`, `return` is `enter`,
/// `bs`, `del`, `pgup`, `pgdn` and `backtab`: the last is Shift Tab). Case does not matter, as it does not for the table.
fn gpui_word(word: &str) -> String {
    fn after<'a>(rest: &'a str, prefixes: &[&str]) -> Option<&'a str> {
        prefixes.iter().find_map(|prefix| rest.strip_prefix(prefix))
    }
    let lower = word.to_lowercase();
    let mut rest = lower.as_str();
    let mut parts: Vec<&str> = Vec::new();
    loop {
        if let Some(next) = after(rest, &["ctrl-", "c-"]) {
            parts.push("ctrl");
            rest = next;
        } else if let Some(next) = after(rest, &["alt-", "meta-", "opt-", "a-", "m-"]) {
            parts.push("alt");
            rest = next;
        } else {
            break;
        }
    }
    let key = match rest {
        "esc" => "escape",
        "return" => "enter",
        "bs" => "backspace",
        "del" => "delete",
        "pgup" => "pageup",
        "pgdn" => "pagedown",
        "backtab" => {
            parts.push("shift");
            "tab"
        }
        other => other,
    };
    parts.push(key);
    parts.join("-")
}

/// What the kitty protocol calls the keys that are not characters.
enum Named {
    /// `CSI 1 ; mods A`: the arrows, Home, End, F1, F2 and F4.
    Letter(char),
    /// `CSI n ; mods ~`.
    Tilde(u16),
    /// `CSI n ; mods u`.
    Code(u32),
}

impl Named {
    fn of(key: &str) -> Option<Named> {
        Some(match key {
            "up" => Named::Letter('A'),
            "down" => Named::Letter('B'),
            "right" => Named::Letter('C'),
            "left" => Named::Letter('D'),
            "home" => Named::Letter('H'),
            "end" => Named::Letter('F'),
            "f1" => Named::Letter('P'),
            "f2" => Named::Letter('Q'),
            // `CSI 1 ; mods R` would be taken for the report of where the cursor is.
            "f3" => Named::Tilde(13),
            "f4" => Named::Letter('S'),
            "insert" => Named::Tilde(2),
            "delete" => Named::Tilde(3),
            "pageup" => Named::Tilde(5),
            "pagedown" => Named::Tilde(6),
            "f5" => Named::Tilde(15),
            "f6" => Named::Tilde(17),
            "f7" => Named::Tilde(18),
            "f8" => Named::Tilde(19),
            "f9" => Named::Tilde(20),
            "f10" => Named::Tilde(21),
            "f11" => Named::Tilde(23),
            "f12" => Named::Tilde(24),
            "escape" => Named::Code(27),
            "enter" => Named::Code(13),
            "tab" => Named::Code(9),
            "backspace" => Named::Code(127),
            _ => {
                let number: u32 = key.strip_prefix('f')?.parse().ok()?;
                (13..=35).contains(&number).then(|| Named::Code(57376 + number - 13))?
            }
        })
    }

    fn number(&self) -> String {
        match self {
            Named::Letter(_) => "1".to_string(),
            Named::Tilde(number) => number.to_string(),
            Named::Code(number) => number.to_string(),
        }
    }

    fn last(&self) -> char {
        match self {
            Named::Letter(letter) => *letter,
            Named::Tilde(_) => '~',
            Named::Code(_) => 'u',
        }
    }
}

/// `CSI number ; modifiers : event ; text final`, with what is left out that need not be said: no modifiers and a
/// press say nothing, and the 1 that names an arrow is dropped with them.
fn sequence(number: &str, mods: u8, event: Event, text: Option<&str>, last: char) -> Vec<u8> {
    let field = match (mods, event) {
        (0, Event::Press) => None,
        (_, Event::Press) => Some((1 + mods).to_string()),
        (_, Event::Repeat) => Some(format!("{}:2", 1 + mods)),
        (_, Event::Release) => Some(format!("{}:3", 1 + mods)),
    };
    let number = if number == "1" && last.is_ascii_uppercase() && field.is_none() { "" } else { number };
    let mut out = format!("\x1b[{number}");
    if field.is_some() || text.is_some() {
        out.push(';');
        out.push_str(field.as_deref().unwrap_or(""));
    }
    if let Some(text) = text {
        out.push(';');
        out.push_str(text);
    }
    out.push(last);
    out.into_bytes()
}

/// The code points of a text, as the protocol writes them.
fn code_points(text: &str) -> String {
    text.chars().map(|ch| (ch as u32).to_string()).collect::<Vec<_>>().join(":")
}

/// The kitty keyboard protocol (<https://sw.kovidgoyal.net/kitty/keyboard-protocol/>), for what the program turned on.
/// `None` is a key for the input method (it is text), or one that means nothing.
///
/// What is left to how it was: Enter, Tab and Backspace without a modifier (so that `reset` can be typed after a
/// program that crashed with the protocol on), the keys of a Mac prompt that are the app's, the arrows with no
/// modifier (they follow the cursor key mode as ever), and anything the program did not ask to have told apart.
fn kitty(ks: &Keystroke, mode: TermMode, option_as_meta: bool, event: Event) -> Option<Vec<u8>> {
    let m = &ks.modifiers;
    let key = ks.key.as_str();
    let all = mode.contains(TermMode::REPORT_ALL_KEYS_AS_ESC);
    let escapes = all || mode.contains(TermMode::DISAMBIGUATE_ESC_CODES);
    // A program that did not ask is told of presses only.
    let event = match (mode.contains(TermMode::REPORT_EVENT_TYPES), event) {
        (true, event) => event,
        (false, Event::Release) => return None,
        (false, _) => Event::Press,
    };
    let old_way = || (event != Event::Release).then(|| legacy(ks, mode, option_as_meta)).flatten();

    if m.platform && matches!(key, "left" | "right" | "backspace") {
        return old_way();
    }
    let mods = u8::from(m.shift) | (2 * u8::from(m.alt)) | (4 * u8::from(m.control)) | (8 * u8::from(m.platform));

    if let Some(named) = Named::of(key) {
        let plain = mods == 0 && event == Event::Press;
        match named {
            Named::Letter(_) | Named::Tilde(_) if plain && !all => return old_way(),
            Named::Code(13 | 9 | 127) if mods == 0 && !all => return old_way(),
            Named::Code(_) if !escapes => return old_way(),
            _ => {}
        }
        return Some(sequence(&named.number(), mods, event, None, named.last()));
    }

    // A character. Alt is part of it only when it is meta: otherwise it makes another character, which is text.
    let mut chars = if key == "space" { " ".chars() } else { key.chars() };
    let (Some(typed), None) = (chars.next(), chars.next()) else {
        return None;
    };
    // What a press types is text for the input method also when the key does not say it (`types_other_than_its_key`), as it is for a program that did not ask for every key.
    if !m.control && !m.alt && !m.platform && crate::os_words::windows_keys() && types_other_than_its_key(ks) {
        return None;
    }
    if m.alt && is_dead(ks) {
        return None;
    }
    let alt = m.alt && option_as_meta;
    // The character that Option makes is text for a program that asked for every key as an escape code too: the key alone says `2` for a typed `@`, so it goes to the input method as
    // text. A program that asked for the text with the key (`REPORT_ASSOCIATED_TEXT`) is told both, as it asked.
    if m.alt && !alt && !m.control && !m.platform && ks.key_char.is_some() && !mode.contains(TermMode::REPORT_ASSOCIATED_TEXT) {
        return None;
    }
    // What a layout types where its key is named by another character is text for a program that asked for every key too, as it is for one that did not: told by the name of its key, the
    // Russian letter on the key called `a` reaches the program as an English `a`, and the full stop of that layout as the `/` that names its key (`types_beside_its_key`).
    if !m.control && !m.alt && !m.platform && types_beside_its_key(ks) {
        return None;
    }
    let ch = if m.control || m.alt { latin_for_cyrillic(typed).unwrap_or(typed) } else { typed };
    let modified = m.control || alt || m.platform;
    if !modified && !all {
        return None;
    }
    if modified && !escapes {
        return old_way();
    }
    let mods = u8::from(m.shift) | (2 * u8::from(alt)) | (4 * u8::from(m.control)) | (8 * u8::from(m.platform));
    let base = ch.to_lowercase().next().unwrap_or(ch);

    let mut number = (base as u32).to_string();
    if mode.contains(TermMode::REPORT_ALTERNATE_KEYS) {
        // What the key makes with Shift, and what it is on the layout the keyboard is made for.
        let shifted = if m.shift {
            ks.key_char.as_deref().and_then(single).filter(|shifted| *shifted != base).or_else(|| {
                let up = base.to_uppercase().next().unwrap_or(base);
                (up != base).then_some(up)
            })
        } else {
            None
        };
        let layout = latin_for_cyrillic(typed).filter(|latin| *latin != base);
        match (shifted, layout) {
            (None, None) => {}
            (shifted, None) => number.push_str(&format!(":{}", shifted.map_or(0, |ch| ch as u32))),
            (shifted, Some(layout)) => {
                number.push_str(&format!(":{}:{}", shifted.map_or(String::new(), |ch| (ch as u32).to_string()), layout as u32))
            }
        }
    }
    // The text it makes, for a program that wants it with the key (and only a key that makes some).
    let text = (all && mode.contains(TermMode::REPORT_ASSOCIATED_TEXT) && !modified && event != Event::Release)
        .then(|| {
            let text = ks.key_char.clone().unwrap_or_else(|| {
                if m.shift { typed.to_uppercase().collect() } else { typed.to_string() }
            });
            code_points(&text)
        });
    Some(sequence(&number, mods, event, text.as_deref(), 'u'))
}

/// Whether the key is a dead key, one that types an accent for the letter that comes next (Option-E, Option-U, Option-I,
/// Option-N and Option-` on the US layout). The system names the accent as what the key makes. Such a key goes to the
/// input method to wait for its letter, also where Option is meant to be Meta: taking it for Meta would send `ESC e`
/// and no accented letter could ever be typed. The keys that make a character of their own (Option-B is "∫") stay Meta.
/// On a PC the grave is no accent of Alt's: it is what a key types (the US layout has no dead grave, and Alt does not change what a key types there), so Alt with it is Alt. A layout that
/// makes it a dead key says so with the press, which the pane has left to the text before it asks what the press is.
fn is_dead(ks: &Keystroke) -> bool {
    ks.key_char.as_deref().and_then(single).is_some_and(|accent| DEAD_ACCENTS.contains(accent) && !(accent == '`' && crate::os_words::windows_keys()))
}

/// Whether a press types a character that its key is not named by, as a Mac names the keys: by the layout of Command (`parse_keystroke` in GPUI's platform for the Mac), with what the layout
/// types in `key_char`. The Russian layout types `ф` on the key called `a`, a full stop on the one called `/`, and `?` with Shift on the one called `&`; a Latin layout types what its key is
/// called, the case of a letter apart, so no press of one is such. A system that names a key by what it types (Linux) has no such press, and Windows is not told here.
fn types_beside_its_key(ks: &Keystroke) -> bool {
    if !cfg!(target_os = "macos") {
        return false;
    }
    let Some(typed) = ks.key_char.as_deref().and_then(single) else { return false };
    let named = if ks.key == "space" { Some(' ') } else { single(&ks.key) };
    named.is_some_and(|named| !named.to_lowercase().eq(typed.to_lowercase()))
}

/// Whether a press types a character that its key does not say, as a PC gives it: Windows names a key by its virtual key, and that is the Latin letter on every layout. The key of `ф` says
/// `a`, the key that an accent was put on says its letter (`a` for `â`), and the space that ends an accent says a space and types the accent. Such a press is text, and it has to reach the input
/// method: the system makes the letter of an accent and the key after it only of presses that went there, and a program that is told `a` for `ф` types an `a`.
fn types_other_than_its_key(ks: &Keystroke) -> bool {
    let Some(typed) = ks.key_char.as_deref() else { return false };
    let says = if ks.key == "space" { " " } else { ks.key.as_str() };
    single(says).is_some() && !typed.chars().flat_map(char::to_lowercase).eq(says.chars().flat_map(char::to_lowercase))
}

/// The accents a dead key types by itself: acute, circumflex, tilde, diaeresis, grave, breve, dot, ring, double acute,
/// ogonek, caron, cedilla and macron.
const DEAD_ACCENTS: &str = "\u{b4}\u{2c6}\u{2dc}\u{a8}`\u{2d8}\u{2d9}\u{2da}\u{2dd}\u{2db}\u{2c7}\u{b8}\u{af}";

/// The one character of a text, if it is one.
fn single(text: &str) -> Option<char> {
    let mut chars = text.chars();
    match (chars.next(), chars.next()) {
        (Some(only), None) => Some(only),
        _ => None,
    }
}

/// How keys are told to a program that did not ask for the kitty protocol, nor modifyOtherKeys.
fn legacy(ks: &Keystroke, mode: TermMode, option_as_meta: bool) -> Option<Vec<u8>> {
    let m = &ks.modifiers;
    let key = ks.key.as_str();

    if m.platform {
        // Command is for the app. These few are the editing keys a Mac user
        // expects to work in a shell prompt.
        return match key {
            "left" => Some(b"\x01".to_vec()),
            "right" => Some(b"\x05".to_vec()),
            "backspace" => Some(b"\x15".to_vec()),
            _ => None,
        };
    }

    // xterm's modifier parameter: 1 + shift + 2 alt + 4 control.
    let param = 1 + u8::from(m.shift) + 2 * u8::from(m.alt) + 4 * u8::from(m.control);
    let app_cursor = mode.contains(TermMode::APP_CURSOR);

    let named = match key {
        "up" => Some(cursor_key('A', param, app_cursor)),
        "down" => Some(cursor_key('B', param, app_cursor)),
        "right" if m.alt && !m.control && !m.shift => Some("\x1bf".to_string()),
        "left" if m.alt && !m.control && !m.shift => Some("\x1bb".to_string()),
        "right" => Some(cursor_key('C', param, app_cursor)),
        "left" => Some(cursor_key('D', param, app_cursor)),
        "home" => Some(cursor_key('H', param, app_cursor)),
        "end" => Some(cursor_key('F', param, app_cursor)),
        "pageup" => Some(tilde_key(5, param)),
        "pagedown" => Some(tilde_key(6, param)),
        "insert" => Some(tilde_key(2, param)),
        "delete" => Some(tilde_key(3, param)),
        "f1" => Some(ss3_key('P', param)),
        "f2" => Some(ss3_key('Q', param)),
        "f3" => Some(ss3_key('R', param)),
        "f4" => Some(ss3_key('S', param)),
        "f5" => Some(tilde_key(15, param)),
        "f6" => Some(tilde_key(17, param)),
        "f7" => Some(tilde_key(18, param)),
        "f8" => Some(tilde_key(19, param)),
        "f9" => Some(tilde_key(20, param)),
        "f10" => Some(tilde_key(21, param)),
        "f11" => Some(tilde_key(23, param)),
        "f12" => Some(tilde_key(24, param)),
        "enter" => Some(if m.alt { "\x1b\r" } else { "\r" }.to_string()),
        "escape" => Some(if m.alt { "\x1b\x1b" } else { "\x1b" }.to_string()),
        "tab" => Some(
            if m.shift {
                "\x1b[Z"
            } else if m.alt {
                "\x1b\t"
            } else {
                "\t"
            }
            .to_string(),
        ),
        "backspace" => Some(
            if m.control {
                "\x08"
            } else if m.alt {
                "\x1b\x7f"
            } else {
                "\x7f"
            }
            .to_string(),
        ),
        "space" if m.control => Some("\0".to_string()),
        "space" if m.alt && option_as_meta => Some("\x1b ".to_string()),
        "space" => return None,
        _ => None,
    };
    if let Some(sequence) = named {
        return Some(sequence.into_bytes());
    }

    // A single character with control or meta held.
    let mut chars = key.chars();
    let (Some(ch), None) = (chars.next(), chars.next()) else {
        return None;
    };
    let ch = if m.control || m.alt {
        latin_for_cyrillic(ch).unwrap_or(ch)
    } else {
        ch
    };

    if m.control {
        let byte = match ch.to_ascii_lowercase() {
            c @ 'a'..='z' => c as u8 - b'a' + 1,
            '@' | '2' | ' ' => 0x00,
            '[' | '3' => 0x1b,
            '\\' | '4' => 0x1c,
            ']' | '5' => 0x1d,
            '^' | '6' => 0x1e,
            '_' | '7' | '/' => 0x1f,
            '8' | '?' => 0x7f,
            _ => return None,
        };
        return Some(if m.alt {
            vec![0x1b, byte]
        } else {
            vec![byte]
        });
    }

    if m.alt && option_as_meta && !is_dead(ks) {
        let ch = if m.shift { ch.to_ascii_uppercase() } else { ch };
        let mut out = vec![0x1b];
        out.extend(ch.to_string().into_bytes());
        return Some(out);
    }

    None
}

/// Arrows, Home and End: `CSI A`, `SS3 A` in application mode, and
/// `CSI 1 ; mod A` with modifiers.
fn cursor_key(last: char, param: u8, app: bool) -> String {
    if param > 1 {
        format!("\x1b[1;{param}{last}")
    } else if app {
        format!("\x1bO{last}")
    } else {
        format!("\x1b[{last}")
    }
}

/// PageUp, Delete, F5 and so on: `CSI n ~`.
fn tilde_key(n: u8, param: u8) -> String {
    if param > 1 {
        format!("\x1b[{n};{param}~")
    } else {
        format!("\x1b[{n}~")
    }
}

/// F1 to F4.
fn ss3_key(last: char, param: u8) -> String {
    if param > 1 {
        format!("\x1b[1;{param}{last}")
    } else {
        format!("\x1bO{last}")
    }
}

/// With the Russian layout active, Ctrl-С is the Cyrillic С, not C. A
/// terminal should still send Ctrl-C, so a Cyrillic key is mapped to the
/// Latin key in the same place on the keyboard.
fn latin_for_cyrillic(ch: char) -> Option<char> {
    latin_for_cyrillic_on(ch, active_layout)
}

/// `latin_for_cyrillic`, with `layout` as the way to ask which layout is active. The letters of the Russian layout are the same on every layout that has them (`и` apart: the plain
/// Ukrainian layout of the system has it on another key), so they never ask; the letters that only the Ukrainian and the Belarusian layouts have stand on keys that the Russian
/// layout gives to other letters, and each of the layouts puts them on keys of its own, so a table of letters alone cannot say which key they are, and the layout is asked for them.
fn latin_for_cyrillic_on(ch: char, layout: impl FnOnce() -> Option<String>) -> Option<char> {
    let lower = ch.to_lowercase().next()?;
    match lower {
        'и' => Some(if layout().as_deref().and_then(Own::of) == Some(Own::Ukrainian) { 's' } else { 'b' }),
        'і' | 'ї' | 'є' | 'ў' => own_key(lower, layout().as_deref().and_then(Own::of)),
        // Every other letter stands where the one table of the Russian layout puts it (the search reads the same table).
        _ => crate::fuzzy::layout::english_key(lower),
    }
}

/// The layouts of the system that put letters of their own on keys of their own. `Ukrainian-QWERTY` and the other layouts that are laid out by sound are none of these.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Own {
    Ukrainian,
    UkrainianPc,
    /// The system calls the Belarusian layout `Byelorussian`.
    Belarusian,
}

impl Own {
    /// The layout that the identifier of an input source (`com.apple.keylayout.Ukrainian`) names, when it is one of these.
    fn of(id: &str) -> Option<Own> {
        let name = id.strip_prefix("com.apple.keylayout.")?;
        if name == "Ukrainian" {
            Some(Own::Ukrainian)
        } else if name == "Ukrainian-PC" {
            Some(Own::UkrainianPc)
        } else if name == "Byelorussian" {
            Some(Own::Belarusian)
        } else {
            None
        }
    }
}

/// The key of a letter that only some layouts have (`і`, `ї`, `є`, `ў`), when `layout` is the one that is active. Where each stands was read from the system's own layout data
/// (`UCKeyTranslate`, macOS 26.5.1, every Cyrillic layout installed): `ї` and `є` are where the Russian layout has `ъ` and `э` on both Ukrainian layouts, `і` is where the Russian layout
/// has `ы` on the Ukrainian-PC layout and where it has `и` on the plain Ukrainian layout and on the Belarusian one, and `ў` is where the Russian layout has `щ`. On any other layout, or
/// with none known, the letter is not told as a key.
fn own_key(letter: char, layout: Option<Own>) -> Option<char> {
    match (layout?, letter) {
        (Own::Ukrainian | Own::Belarusian, 'і') => Some('b'),
        (Own::UkrainianPc, 'і') => Some('s'),
        (Own::Ukrainian | Own::UkrainianPc, 'ї') => Some(']'),
        (Own::Ukrainian | Own::UkrainianPc, 'є') => Some('\''),
        (Own::Belarusian, 'ў') => Some('o'),
        _ => None,
    }
}

/// The identifier of the keyboard layout that is active now (`com.apple.keylayout.Russian`), from the Text Input Sources of the system. Only the main thread may ask them (a call from any other
/// aborts the program), so another thread gets no answer, as does a test, which runs on another thread, and a system that has no such call.
#[cfg(all(target_os = "macos", not(test)))]
fn active_layout() -> Option<String> {
    use std::ffi::{CStr, c_char, c_void};
    #[link(name = "Carbon", kind = "framework")]
    unsafe extern "C" {
        fn TISCopyCurrentKeyboardInputSource() -> *const c_void;
        fn TISGetInputSourceProperty(source: *const c_void, key: *const c_void) -> *const c_void;
        static kTISPropertyInputSourceID: *const c_void;
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFStringGetCString(string: *const c_void, buffer: *mut c_char, size: isize, encoding: u32) -> u8;
        fn CFRelease(value: *const c_void);
    }
    const UTF8: u32 = 0x0800_0100;
    // SAFETY: only the main thread gets here; the source is owned by this function (a Copy) and released once; the identifier is borrowed from it, copied into the buffer, which the call
    // ends with a zero byte whatever it holds, and read before the release.
    unsafe {
        if libc::pthread_main_np() == 0 {
            return None;
        }
        let source = TISCopyCurrentKeyboardInputSource();
        if source.is_null() {
            return None;
        }
        let id = TISGetInputSourceProperty(source, kTISPropertyInputSourceID);
        let mut buffer = [0 as c_char; 256];
        let told = !id.is_null() && CFStringGetCString(id, buffer.as_mut_ptr(), buffer.len() as isize, UTF8) != 0;
        let layout = told.then(|| CStr::from_ptr(buffer.as_ptr()).to_string_lossy().into_owned());
        CFRelease(source);
        layout
    }
}

#[cfg(not(all(target_os = "macos", not(test))))]
fn active_layout() -> Option<String> {
    None
}

/// Which Option keys are down, by side. GPUI's keystroke says only that Option is held; the system's own event says which one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OptionsHeld {
    pub left: bool,
    pub right: bool,
}

impl OptionsHeld {
    /// Whether the event said which Option key it was. An event that software made (a remote desktop, a tool that sends keys) may carry no side.
    pub fn is_known(self) -> bool {
        self.left || self.right
    }
}

/// The Option keys that are down in the key event that the app is handling now. A scripted run says them itself (`scripted_options`); otherwise
/// the system's own event does (`system_options_held`).
pub fn options_held_now() -> Option<OptionsHeld> {
    #[cfg(feature = "offscreen")]
    if let Some(held) = scripted_options() {
        return Some(held);
    }
    system_options_held()
}

/// What a scripted run says is held, `CURSIO_OPTION_HELD=left|right|both`: a `key` step carries no system event, so a script cannot press one Option
/// key and not the other, and a walk of `option_as_meta = "left"` and `"right"` would never see a side. Only the offscreen build, which scripts run
/// on, looks at the variable; the app that a person has never reads it.
#[cfg(feature = "offscreen")]
fn scripted_options() -> Option<OptionsHeld> {
    match std::env::var("CURSIO_OPTION_HELD").ok()?.trim() {
        "left" => Some(OptionsHeld { left: true, right: false }),
        "right" => Some(OptionsHeld { left: false, right: true }),
        "both" => Some(OptionsHeld { left: true, right: true }),
        _ => None,
    }
}

/// The Option keys that are down in the key event that the app is handling now, as the system's own event says them (the device bits of its
/// modifier flags: IOKit's `NX_DEVICELALTKEYMASK` and `NX_DEVICERALTKEYMASK`). None where there is no event to ask: off the main thread, in a
/// test, for a press that a script made (`key` steps carry no system event), or an event in hand that is not a key.
#[cfg(target_os = "macos")]
fn system_options_held() -> Option<OptionsHeld> {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSEventType};
    const LEFT: usize = 0x20;
    const RIGHT: usize = 0x40;
    let mtm = MainThreadMarker::new()?;
    let event = NSApplication::sharedApplication(mtm).currentEvent()?;
    if !matches!(event.r#type(), NSEventType::KeyDown | NSEventType::KeyUp) {
        return None;
    }
    let flags = event.modifierFlags().bits();
    Some(OptionsHeld { left: flags & LEFT != 0, right: flags & RIGHT != 0 })
}

#[cfg(not(target_os = "macos"))]
fn system_options_held() -> Option<OptionsHeld> {
    None
}

/// Whether the Option key held with this press sends Alt (an Escape before the key) or types the character that the layout has for it. The answer
/// is the `option_as_meta` that `encode_event` takes, so what Alt makes is what it always made, on the main screen, on the alternate screen and for
/// a program that asked for the kitty protocol alike: only which Option key counts as Alt is decided here. The system is asked which side is down
/// only for `left` and `right`, and only for a press that has Option in it.
pub fn option_is_alt(key: OptionKey, ks: &Keystroke) -> bool {
    let held = if ks.modifiers.alt && matches!(key, OptionKey::Left | OptionKey::Right) { options_held_now() } else { None };
    option_is_alt_with(key, held, ks)
}

/// `option_is_alt` with the Option keys that are down given, so that each way can be tried. A side that is not known (`None`, or an event with no
/// Option device bit) is Alt, as every Option was before sides. When both are down, the key that is Alt decides: it is down on purpose.
pub fn option_is_alt_with(key: OptionKey, held: Option<OptionsHeld>, ks: &Keystroke) -> bool {
    match key {
        OptionKey::Alt => true,
        OptionKey::Special => false,
        OptionKey::Left | OptionKey::Right => match held {
            Some(held) if held.is_known() => {
                if key == OptionKey::Left {
                    held.left
                } else {
                    held.right
                }
            }
            _ => true,
        },
        // A PC has no Option that types signs: what a layout makes under AltGr is Control and Alt together, which the pane leaves to the text before it asks, and Alt alone types what the key types
        // plain (the `;` of the key of `q` of a Greek keyboard, a slash on the same key of a Hebrew one), so it is Alt on every key.
        OptionKey::Auto => crate::os_words::windows_keys() || !types_a_sign(ks),
    }
}

/// Whether the layout types a plain sign under Option for this key (the `@` on the L of a German keyboard, the `|` on its 7): the one thing that
/// Alt would take away from a person on that layout. The system said it in `key_char`, which is what the press types. What a layout types under
/// Option that is no plain sign (the `∫` of Option-B on a US keyboard, an accent that waits for its letter), the key's own letter, and nothing at
/// all, leave Alt where it is.
fn types_a_sign(ks: &Keystroke) -> bool {
    let Some(typed) = ks.key_char.as_deref().and_then(single) else { return false };
    typed.is_ascii_graphic() && !typed.to_string().eq_ignore_ascii_case(&ks.key)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode(ks: &Keystroke, mode: TermMode, option_as_meta: bool) -> Option<Vec<u8>> {
        encode_event(ks, mode, option_as_meta, Event::Press)
    }

    fn enc(source: &str, mode: TermMode) -> Option<Vec<u8>> {
        encode(&crate::testkit::keys::parse(source).unwrap(), mode, true)
    }

    #[test]
    fn arrows_follow_the_cursor_key_mode() {
        assert_eq!(enc("up", TermMode::NONE).unwrap(), b"\x1b[A");
        assert_eq!(enc("up", TermMode::APP_CURSOR).unwrap(), b"\x1bOA");
        assert_eq!(enc("ctrl-right", TermMode::NONE).unwrap(), b"\x1b[1;5C");
    }

    #[test]
    fn control_letters_become_control_codes() {
        assert_eq!(enc("ctrl-c", TermMode::NONE).unwrap(), vec![3]);
        assert_eq!(enc("ctrl-alt-a", TermMode::NONE).unwrap(), vec![0x1b, 1]);
    }

    #[test]
    fn a_dead_key_is_left_to_the_input_method_also_where_option_is_meta() {
        let typing = |source: &str, text: &str| {
            let mut keystroke = crate::testkit::keys::parse(source).unwrap();
            keystroke.key_char = Some(text.to_string());
            keystroke
        };
        // Option-E, -U, -I, -N and -` on the US layout wait for the letter that goes under the accent.
        for (source, accent) in [("alt-e", "\u{b4}"), ("alt-u", "\u{a8}"), ("alt-i", "\u{2c6}"), ("alt-n", "\u{2dc}"), ("alt-`", "`")] {
            assert!(encode(&typing(source, accent), TermMode::NONE, true).is_none(), "{source}");
            assert!(encode(&typing(source, accent), TermMode::NONE, false).is_none(), "{source}");
        }
        // A key that makes a character of its own is Meta as ever.
        assert_eq!(encode(&typing("alt-b", "\u{222b}"), TermMode::NONE, true).unwrap(), b"\x1bb");
        assert_eq!(encode(&typing("alt-f", "\u{192}"), TermMode::NONE, true).unwrap(), b"\x1bf");
        // And a keystroke the platform gave no text for is Meta too.
        assert_eq!(enc("alt-e", TermMode::NONE).unwrap(), b"\x1be");
        // A program that asked for the kitty protocol is told no more of a dead key than one that did not: the letter
        // that comes of it is text.
        let kitty_on = TermMode::KITTY_KEYBOARD_PROTOCOL | TermMode::DISAMBIGUATE_ESC_CODES;
        assert!(encode(&typing("alt-e", "\u{b4}"), kitty_on, true).is_none());
        assert_eq!(encode(&typing("alt-b", "\u{222b}"), kitty_on, true).unwrap(), b"\x1b[98;3u");
    }

    #[test]
    fn control_works_on_the_russian_layout() {
        assert_eq!(enc("ctrl-с", TermMode::NONE).unwrap(), vec![3]);
    }

    #[test]
    fn meta_prefixes_escape() {
        assert_eq!(enc("alt-b", TermMode::NONE).unwrap(), b"\x1bb");
        assert_eq!(enc("alt-left", TermMode::NONE).unwrap(), b"\x1bb");
    }

    #[test]
    fn plain_text_takes_the_input_method() {
        assert!(enc("a", TermMode::NONE).is_none());
        assert!(enc("space", TermMode::NONE).is_none());
    }

    #[test]
    fn function_keys() {
        assert_eq!(enc("f1", TermMode::NONE).unwrap(), b"\x1bOP");
        assert_eq!(enc("f5", TermMode::NONE).unwrap(), b"\x1b[15~");
        assert_eq!(enc("shift-tab", TermMode::NONE).unwrap(), b"\x1b[Z");
    }

    /// What the screen knows once a program has pushed these flags (1 disambiguate, 2 event types, 4 alternate keys,
    /// 8 all keys, 16 text), as `CSI > flags u` does.
    fn flags(bits: u8) -> TermMode {
        TermMode::from(alacritty_terminal::vte::ansi::KeyboardModes::from_bits_truncate(bits))
    }

    fn kit(source: &str, bits: u8) -> Option<String> {
        encode(&crate::testkit::keys::parse(source).unwrap(), flags(bits), true).map(|bytes| String::from_utf8(bytes).unwrap())
    }

    fn kit_event(source: &str, bits: u8, event: Event) -> Option<String> {
        encode_event(&crate::testkit::keys::parse(source).unwrap(), flags(bits), true, event).map(|bytes| String::from_utf8(bytes).unwrap())
    }

    #[test]
    fn a_program_that_asked_to_have_keys_told_apart_is_told_by_the_spec() {
        // Escape is told from the start of a sequence; control and alt letters, from the control codes.
        assert_eq!(kit("escape", 1).unwrap(), "\x1b[27u");
        assert_eq!(kit("ctrl-a", 1).unwrap(), "\x1b[97;5u");
        assert_eq!(kit("alt-a", 1).unwrap(), "\x1b[97;3u");
        assert_eq!(kit("ctrl-alt-a", 1).unwrap(), "\x1b[97;7u");
        assert_eq!(kit("ctrl-shift-i", 1).unwrap(), "\x1b[105;6u");
        assert_eq!(kit("alt-shift-a", 1).unwrap(), "\x1b[97;4u");
        // Ctrl-I is not Tab, and Ctrl-M is not Enter.
        assert_eq!(kit("ctrl-i", 1).unwrap(), "\x1b[105;5u");
        assert_eq!(kit("ctrl-m", 1).unwrap(), "\x1b[109;5u");
        assert_eq!(kit("ctrl-[", 1).unwrap(), "\x1b[91;5u");
        assert_eq!(kit("ctrl-space", 1).unwrap(), "\x1b[32;5u");
        // The usual three stay as they were, but not with a modifier: that is how Shift+Enter is told from Enter.
        assert_eq!(kit("enter", 1).unwrap(), "\r");
        assert_eq!(kit("tab", 1).unwrap(), "\t");
        assert_eq!(kit("backspace", 1).unwrap(), "\x7f");
        assert_eq!(kit("shift-enter", 1).unwrap(), "\x1b[13;2u");
        assert_eq!(kit("ctrl-enter", 1).unwrap(), "\x1b[13;5u");
        assert_eq!(kit("alt-enter", 1).unwrap(), "\x1b[13;3u");
        assert_eq!(kit("shift-tab", 1).unwrap(), "\x1b[9;2u");
        assert_eq!(kit("ctrl-backspace", 1).unwrap(), "\x1b[127;5u");
        // Text is for the input method, with or without Shift.
        assert!(kit("a", 1).is_none());
        assert!(kit("shift-a", 1).is_none());
        assert!(kit("space", 1).is_none());
        // Super (Command) is the app's, but what is left over reaches the program; the Mac prompt's own keys stay.
        assert_eq!(kit("cmd-s", 1).unwrap(), "\x1b[115;9u");
        assert_eq!(kit("cmd-left", 1).unwrap(), "\x01");
        assert_eq!(kit("cmd-backspace", 1).unwrap(), "\x15");
    }

    #[test]
    fn the_keys_that_are_not_characters_keep_their_forms_and_say_their_modifiers() {
        assert_eq!(kit("up", 1).unwrap(), "\x1b[A");
        assert_eq!(enc("up", flags(1) | TermMode::APP_CURSOR).unwrap(), b"\x1bOA");
        assert_eq!(kit("ctrl-up", 1).unwrap(), "\x1b[1;5A");
        assert_eq!(kit("shift-home", 1).unwrap(), "\x1b[1;2H");
        // Not the word-wise ESC b of the legacy table: a program that can tell is told.
        assert_eq!(kit("alt-left", 1).unwrap(), "\x1b[1;3D");
        assert_eq!(kit("f1", 1).unwrap(), "\x1bOP");
        assert_eq!(kit("ctrl-f1", 1).unwrap(), "\x1b[1;5P");
        assert_eq!(kit("f3", 1).unwrap(), "\x1bOR");
        assert_eq!(kit("shift-f3", 1).unwrap(), "\x1b[13;2~");
        assert_eq!(kit("f5", 1).unwrap(), "\x1b[15~");
        assert_eq!(kit("ctrl-delete", 1).unwrap(), "\x1b[3;5~");
        assert_eq!(kit("pageup", 1).unwrap(), "\x1b[5~");
        assert_eq!(kit("f13", 1).unwrap(), "\x1b[57376u");
    }

    #[test]
    fn a_program_that_asked_for_less_gets_the_old_bytes_for_what_it_did_not_ask_about() {
        // Only event types, or only alternate keys: Escape and Ctrl-A are as they were.
        for bits in [2, 4, 16] {
            assert_eq!(kit("escape", bits).unwrap(), "\x1b");
            assert_eq!(kit("ctrl-a", bits).unwrap(), "\x01");
            assert_eq!(kit("alt-enter", bits).unwrap(), "\x1b\r");
            assert_eq!(kit("shift-tab", bits).unwrap(), "\x1b[Z");
        }
        // The protocol with nothing turned on is no protocol.
        assert_eq!(kit("ctrl-a", 0).unwrap(), "\x01");
        assert_eq!(kit("escape", 0).unwrap(), "\x1b");
    }

    #[test]
    fn every_key_as_an_escape_code_when_the_program_asks_for_it() {
        assert_eq!(kit("a", 8).unwrap(), "\x1b[97u");
        assert_eq!(kit("shift-a", 8).unwrap(), "\x1b[97;2u");
        assert_eq!(kit("enter", 8).unwrap(), "\x1b[13u");
        assert_eq!(kit("tab", 8).unwrap(), "\x1b[9u");
        assert_eq!(kit("backspace", 8).unwrap(), "\x1b[127u");
        assert_eq!(kit("space", 8).unwrap(), "\x1b[32u");
        assert_eq!(kit("up", 8).unwrap(), "\x1b[A");
        assert_eq!(kit("1", 8).unwrap(), "\x1b[49u");
    }

    #[test]
    fn presses_repeats_and_releases_are_told_to_a_program_that_asked() {
        // Flags 1 and 2: the spec's `CSI 1 ; 1 : 3 A` for a release of Up.
        assert_eq!(kit_event("up", 3, Event::Press).unwrap(), "\x1b[A");
        assert_eq!(kit_event("up", 3, Event::Repeat).unwrap(), "\x1b[1;1:2A");
        assert_eq!(kit_event("up", 3, Event::Release).unwrap(), "\x1b[1;1:3A");
        assert_eq!(kit_event("ctrl-a", 3, Event::Release).unwrap(), "\x1b[97;5:3u");
        assert_eq!(kit_event("escape", 3, Event::Release).unwrap(), "\x1b[27;1:3u");
        // Text, Enter, Tab and Backspace have no releases (and repeat as they were) unless every key is told.
        assert!(kit_event("a", 3, Event::Release).is_none());
        assert!(kit_event("enter", 3, Event::Release).is_none());
        assert_eq!(kit_event("enter", 3, Event::Repeat).unwrap(), "\r");
        assert_eq!(kit_event("a", 11, Event::Release).unwrap(), "\x1b[97;1:3u");
        assert_eq!(kit_event("a", 11, Event::Repeat).unwrap(), "\x1b[97;1:2u");
        assert_eq!(kit_event("enter", 11, Event::Release).unwrap(), "\x1b[13;1:3u");
        // A program that did not ask hears of presses alone, whatever the system does.
        assert!(kit_event("up", 1, Event::Release).is_none());
        assert_eq!(kit_event("up", 1, Event::Repeat).unwrap(), "\x1b[A");
        assert!(encode_event(&Keystroke::parse("up").unwrap(), TermMode::NONE, true, Event::Release).is_none());
    }

    #[test]
    fn alternate_keys_and_text_are_added_for_the_programs_that_want_them() {
        let with_text = |source: &str, text: &str, bits: u8| {
            let mut keystroke = crate::testkit::keys::parse(source).unwrap();
            keystroke.key_char = Some(text.to_string());
            encode(&keystroke, flags(bits), true).map(|bytes| String::from_utf8(bytes).unwrap())
        };
        // Text goes with the key when the key is sent as an escape code.
        assert_eq!(with_text("a", "a", 8 | 16).unwrap(), "\x1b[97;;97u");
        assert_eq!(with_text("shift-a", "A", 4 | 8 | 16).unwrap(), "\x1b[97:65;2;65u");
        // The shifted key of one that has no letter of its own, from what it typed.
        assert_eq!(with_text("shift-1", "!", 4 | 8).unwrap(), "\x1b[49:33;2u");
        // And the key on the Latin layout, for the Russian one.
        assert_eq!(with_text("ctrl-с", "с", 1 | 4).unwrap(), "\x1b[99;5u");
        assert_eq!(with_text("к", "к", 4 | 8).unwrap(), "\x1b[1082::114u");
        // A control key makes no text.
        assert_eq!(with_text("ctrl-a", "a", 1 | 8 | 16).unwrap(), "\x1b[97;5u");
    }

    #[test]
    fn control_on_the_russian_layout_is_the_latin_key_to_a_program_that_asked() {
        assert_eq!(kit("ctrl-с", 1).unwrap(), "\x1b[99;5u");
        assert_eq!(kit("alt-ф", 1).unwrap(), "\x1b[97;3u");
    }
}

#[cfg(test)]
mod option_tests;

#[cfg(test)]
mod option_text_tests;

#[cfg(test)]
mod windows_edit_tests;

#[cfg(test)]
mod word_tests;

#[cfg(test)]
mod agents_tests;

#[cfg(test)]
mod layout_tests;

#[cfg(test)]
mod windows_text_tests;

// What the layouts of Windows make of the keys, told to a program that asked for every key: the rows of the fixtures as GPUI makes them presses, and the chords on them.
#[cfg(test)]
mod windows_layout_tests;

// What a Control-C is told as after a program that died with its keyboard flags on: the emulator of `osc` and the encoding of a key here, read together.
#[cfg(all(test, feature = "gui"))]
mod keyboard_flags_tests;

// What a Mac says of a press that types a letter of a layout that is not Latin, and what a program that asked for every key is told of it.
#[cfg(all(test, target_os = "macos"))]
mod mac_layout_tests;
