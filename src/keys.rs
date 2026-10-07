//! Keystrokes to the bytes a terminal program expects.
//!
//! Plain text is not handled here: it reaches the terminal through the input
//! method (`replace_text_in_range`), which is also what makes dead keys,
//! Cyrillic and CJK input work. This covers everything else: named keys,
//! control and meta combinations.

use alacritty_terminal::term::TermMode;
use gpui_kit::Keystroke;

/// The bytes for a keystroke, or `None` when it is plain text (or means
/// nothing to a terminal) and should take the input-method path.
pub fn encode(ks: &Keystroke, mode: TermMode, option_as_meta: bool) -> Option<Vec<u8>> {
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

    if m.alt && option_as_meta {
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
    Some(match ch.to_lowercase().next()? {
        'й' => 'q',
        'ц' => 'w',
        'у' => 'e',
        'к' => 'r',
        'е' => 't',
        'н' => 'y',
        'г' => 'u',
        'ш' => 'i',
        'щ' => 'o',
        'з' => 'p',
        'х' => '[',
        'ъ' => ']',
        'ф' => 'a',
        'ы' => 's',
        'в' => 'd',
        'а' => 'f',
        'п' => 'g',
        'р' => 'h',
        'о' => 'j',
        'л' => 'k',
        'д' => 'l',
        'ж' => ';',
        'э' => '\'',
        'я' => 'z',
        'ч' => 'x',
        'с' => 'c',
        'м' => 'v',
        'и' => 'b',
        'т' => 'n',
        'ь' => 'm',
        'б' => ',',
        'ю' => '.',
        'ё' => '`',
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn enc(source: &str, mode: TermMode) -> Option<Vec<u8>> {
        encode(&Keystroke::parse(source).unwrap(), mode, true)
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
}
