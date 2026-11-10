//! The bytes of a key that a `[keys]` entry types (`word_bytes`, `build132`, b648): the words are the ones `cursio keys` takes and its table is the
//! first one used, so a pane that did not ask for the kitty keyboard protocol hears what `cursio keys` would have typed; a program that asked is told
//! the key by the terminal's own encoder (`encode_event`) as far as the flags it turned on go.

use super::*;
use crate::control::key_bytes;

/// What the program in the pane asked for with `CSI > 1 u`: the escape codes told apart, and nothing else.
fn asked() -> TermMode {
    TermMode::DISAMBIGUATE_ESC_CODES
}

fn text(bytes: Option<Vec<u8>>) -> Option<String> {
    bytes.map(|bytes| String::from_utf8(bytes).unwrap())
}

#[test]
fn a_pane_that_did_not_ask_for_the_protocol_hears_what_cursio_keys_types() {
    for (word, bytes) in [("ctrl-u", "\x15"), ("alt-b", "\x1bb"), ("f5", "\x1b[15~"), ("shift-tab", "\x1b[Z"), ("enter", "\r"), ("left", "\x1b[D"), ("a", "a")] {
        assert_eq!(text(word_bytes(word, TermMode::empty())).as_deref(), Some(bytes), "{word}");
        assert_eq!(word_bytes(word, TermMode::empty()), key_bytes(word, false), "{word}: the entry and `cursio keys` read one table");
    }
}

#[test]
fn the_arrows_follow_the_cursor_key_mode_as_cursio_keys_does() {
    assert_eq!(text(word_bytes("up", TermMode::APP_CURSOR)).as_deref(), Some("\x1bOA"));
    assert_eq!(word_bytes("up", TermMode::APP_CURSOR), key_bytes("up", true));
    assert_eq!(text(word_bytes("up", TermMode::empty())).as_deref(), Some("\x1b[A"));
}

#[test]
fn a_program_that_asked_for_the_protocol_is_told_the_key_as_the_terminals_own_keyboard_tells_it() {
    assert_eq!(text(word_bytes("ctrl-u", asked())).as_deref(), Some("\x1b[117;5u"));
    assert_eq!(text(word_bytes("alt-b", asked())).as_deref(), Some("\x1b[98;3u"));
    assert_eq!(text(word_bytes("shift-tab", asked())).as_deref(), Some("\x1b[9;2u"));
    assert_eq!(text(word_bytes("esc", asked())).as_deref(), Some("\x1b[27u"), "Escape is told from the start of a sequence");
    // What the protocol leaves as it was stays as it was, and so does the table's answer where the encoder says nothing.
    assert_eq!(text(word_bytes("f5", asked())).as_deref(), Some("\x1b[15~"));
    assert_eq!(text(word_bytes("enter", asked())).as_deref(), Some("\r"));
    assert_eq!(text(word_bytes("a", asked())).as_deref(), Some("a"), "a plain character is text");
}

#[test]
fn the_flags_of_the_pane_decide_not_the_words_of_the_entry() {
    let with_flags = |bits: u8| TermMode::from(alacritty_terminal::vte::ansi::KeyboardModes::from_bits_truncate(bits));
    // Alt-b is Esc b to a program that asked for nothing and CSI 98;3 u to one that asked to have the escape codes told apart.
    assert_eq!(text(word_bytes("alt-b", with_flags(0))).as_deref(), Some("\x1bb"));
    assert_eq!(text(word_bytes("alt-b", with_flags(1))).as_deref(), Some("\x1b[98;3u"));
}

#[test]
fn a_word_that_is_no_key_has_no_bytes() {
    for word in ["foo", "ctrl-", "ctrl-1", "", "yes please"] {
        assert_eq!(word_bytes(word, TermMode::empty()), None, "{word:?}");
        assert_eq!(word_bytes(word, asked()), None, "{word:?} to a program that asked");
    }
}

#[test]
fn the_names_that_cursio_keys_has_and_gpui_has_not_are_written_as_gpui_writes_them() {
    for (word, gpui) in [
        ("esc", "escape"),
        ("return", "enter"),
        ("bs", "backspace"),
        ("del", "delete"),
        ("pgup", "pageup"),
        ("pgdn", "pagedown"),
        ("backtab", "shift-tab"),
        ("c-x", "ctrl-x"),
        ("m-x", "alt-x"),
        ("meta-left", "alt-left"),
        ("opt-f", "alt-f"),
        ("a-f", "alt-f"),
        ("Ctrl-U", "ctrl-u"),
        ("alt-esc", "alt-escape"),
        ("ctrl-alt-up", "ctrl-alt-up"),
        ("shift-tab", "shift-tab"),
        ("f12", "f12"),
    ] {
        assert_eq!(gpui_word(word), gpui, "{word}");
        assert!(crate::testkit::keys::parse(&gpui_word(word)).is_ok(), "{word} reads as a keystroke of GPUI's");
    }
}

/// b901: a word that `cursio keys` and the terminal's own keyboard both know types the same bytes, or an entry that is told one way and a script
/// that is told the other mean two keys by one word. `alt-up` was an Escape and then the arrow in the table (`ESC ESC [ A`) and `CSI 1;3 A` from the
/// keyboard; the table put an Escape in front of every key with Alt, and a program reads that as Escape and then the key.
#[test]
fn cursio_keys_and_the_terminals_keyboard_type_the_same_bytes_for_the_words_both_know() {
    let named = [
        "up", "down", "left", "right", "home", "end", "pageup", "pagedown", "insert", "delete", "f1", "f2", "f3", "f4", "f5", "f6", "f7", "f8", "f9",
        "f10", "f11", "f12", "enter", "tab", "backspace", "escape",
    ];
    let mut words: Vec<String> = Vec::new();
    for key in named {
        words.push(key.to_string());
        words.push(format!("alt-{key}"));
    }
    words.extend(["ctrl-u", "ctrl-space", "ctrl-[", "alt-b", "alt-space", "alt-ctrl-u", "shift-tab"].map(String::from));
    for word in &words {
        let key = crate::testkit::keys::parse(&gpui_word(word)).unwrap_or_else(|_| panic!("{word} reads as a keystroke of GPUI's"));
        for (mode, application) in [(TermMode::empty(), false), (TermMode::APP_CURSOR, true)] {
            let table = key_bytes(word, application);
            assert!(table.is_some(), "{word}: the table knows the word");
            assert_eq!(table, legacy(&key, mode, true), "{word} (application cursor keys {application}): `cursio keys` and the keyboard type one thing");
        }
    }
}
