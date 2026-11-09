//! A modifier tapped twice (`taps.rs`): what counts as a double tap, with a clock that is stepped by hand and never slept on; what the file says
//! of one (`double-cmd`), what the page hears of a lone modifier, who has a double tap, and what a window listens for because of it.

use super::chains::Armed;
use super::chord::Chord;
use super::edit::{self, Heard, Token};
use super::table::{ROWS, row_of};
use super::taps::{DOUBLE, Tap, Taps, is_double};
use crate::config::KeysConfig;
use gpui_kit::{Keystroke, Modifiers};
use std::time::{Duration, Instant};

fn ms(from: Instant, millis: u64) -> Instant {
    from + Duration::from_millis(millis)
}

fn keys(rows: &[(&str, &[&str])]) -> KeysConfig {
    KeysConfig {
        rows: rows.iter().map(|(id, list)| (id.to_string(), list.iter().map(|word| word.to_string()).collect())).collect(),
        ..KeysConfig::default()
    }
}

/// A modifier let go alone, as the window is told it.
fn lone(key: &str) -> Keystroke {
    Keystroke { modifiers: Modifiers::default(), key: key.to_string(), key_char: None }
}

#[test]
fn two_taps_of_one_modifier_within_300_ms_are_a_double_tap() {
    let t0 = Instant::now();
    let mut taps = Taps::default();
    assert_eq!(taps.press("platform", t0), None, "one tap is half");
    assert_eq!(taps.waiting(ms(t0, 100)), Some(Tap::Cmd));
    assert_eq!(taps.press("platform", ms(t0, 120)), Some(Tap::Cmd));
    assert_eq!(taps.waiting(ms(t0, 121)), None, "a double tap uses its taps up");
}

#[test]
fn the_second_tap_is_waited_for_three_hundred_milliseconds_and_not_a_moment_more() {
    let t0 = Instant::now();
    assert_eq!(DOUBLE, Duration::from_millis(300));
    assert!(is_double(t0, ms(t0, 300)) && !is_double(t0, ms(t0, 301)));
    let mut taps = Taps::default();
    taps.press("shift", t0);
    assert_eq!(taps.press("shift", ms(t0, 300)), Some(Tap::Shift), "exactly 300 ms is in time");
    let mut late = Taps::default();
    late.press("shift", t0);
    assert_eq!(late.press("shift", ms(t0, 301)), None, "a tap that is late is a new first tap");
    assert_eq!(late.waiting(ms(t0, 302)), Some(Tap::Shift));
    assert_eq!(late.press("shift", ms(t0, 500)), Some(Tap::Shift), "and the one after it, in time, is the second");
}

#[test]
fn a_tap_of_another_modifier_is_not_the_second() {
    let t0 = Instant::now();
    let mut taps = Taps::default();
    taps.press("platform", t0);
    assert_eq!(taps.press("alt", ms(t0, 50)), None);
    assert_eq!(taps.press("alt", ms(t0, 100)), Some(Tap::Alt), "the second tap of Option is the one that counts for Option");
}

#[test]
fn any_other_key_between_two_taps_ends_the_count() {
    let t0 = Instant::now();
    for between in ["a", "escape", "enter", "f5", "function", "left"] {
        let mut taps = Taps::default();
        taps.press("control", t0);
        assert_eq!(taps.press(between, ms(t0, 40)), None, "{between}");
        assert_eq!(taps.press("control", ms(t0, 80)), None, "{between}: the first tap is gone, so this is a first one");
        assert_eq!(taps.waiting(ms(t0, 81)), Some(Tap::Ctrl), "{between}");
    }
}

#[test]
fn three_taps_are_one_double_tap_and_a_tap_that_begins_another() {
    let t0 = Instant::now();
    let mut taps = Taps::default();
    taps.press("platform", t0);
    assert_eq!(taps.press("platform", ms(t0, 100)), Some(Tap::Cmd));
    assert_eq!(taps.press("platform", ms(t0, 200)), None, "the third is a first tap");
    assert_eq!(taps.press("platform", ms(t0, 300)), Some(Tap::Cmd), "and the fourth is the second of that one");
}

#[test]
fn a_count_that_is_reset_starts_over() {
    let t0 = Instant::now();
    let mut taps = Taps::default();
    taps.press("alt", t0);
    taps.reset();
    assert_eq!(taps.press("alt", ms(t0, 10)), None);
}

#[test]
fn the_four_modifiers_are_the_keys_the_window_names_for_a_lone_modifier() {
    for (tap, key, word, glyph) in [
        (Tap::Cmd, "platform", "cmd", "\u{2318}"),
        (Tap::Alt, "alt", "alt", "\u{2325}"),
        (Tap::Ctrl, "control", "ctrl", "\u{2303}"),
        (Tap::Shift, "shift", "shift", "\u{21e7}"),
    ] {
        assert_eq!((tap.key(), tap.word(), tap.glyph().as_str()), (key, word, glyph));
        assert_eq!(Tap::of_key(key), Some(tap));
        assert_eq!(Tap::parse(word), Some(tap));
    }
    assert_eq!(Tap::of_key("function"), None, "the function key is not one that is tapped twice");
    assert_eq!(Tap::of_key("a"), None);
    for (word, tap) in [("command", Tap::Cmd), ("super", Tap::Cmd), ("option", Tap::Alt), ("control", Tap::Ctrl), ("SHIFT", Tap::Shift), (" cmd ", Tap::Cmd)] {
        assert_eq!(Tap::parse(word), Some(tap), "{word}");
    }
    for word in ["", "fn", "function", "meta", "cmd-shift", "a"] {
        assert_eq!(Tap::parse(word), None, "{word}");
    }
}

#[test]
fn a_double_tap_is_a_word_of_the_file_and_is_read_and_written_the_same() {
    for (word, tap) in [("double-cmd", Tap::Cmd), ("double-alt", Tap::Alt), ("double-ctrl", Tap::Ctrl), ("double-shift", Tap::Shift)] {
        let token = Token::parse(word).unwrap_or_else(|| panic!("{word} is a double tap"));
        assert_eq!(token, Token::Double(tap));
        assert_eq!(token.unparse(), word);
        assert!(token.is_double() && !token.is_chain());
        assert_eq!(Token::parse(&token.unparse()), Some(token));
    }
    // GPUI's other spellings are read and written as ours.
    assert_eq!(Token::parse("double-option").map(|token| token.unparse()), Some("double-alt".to_string()));
    assert_eq!(Token::parse("double-control").map(|token| token.unparse()), Some("double-ctrl".to_string()));
    assert_eq!(Token::parse("double-command").map(|token| token.unparse()), Some("double-cmd".to_string()));
    for word in ["double-", "double-fn", "double cmd", "double-cmd-shift", "double-a", "double", "doubleshift"] {
        assert_eq!(Token::parse(word), None, "{word}");
    }
    // A chord that is a key named double is still not a double tap: there is no such key.
    assert_eq!(Chord::parse("double-cmd"), None);
}

#[test]
fn a_double_tap_is_drawn_as_the_modifier_twice() {
    assert_eq!(Token::Double(Tap::Cmd).glyphs(), "\u{2318}\u{2318}");
    assert_eq!(Token::Double(Tap::Shift).glyphs(), "\u{21e7}\u{21e7}");
    assert_eq!(Token::Double(Tap::Alt).glyphs_after(Some(&Chord::parse("ctrl-b").expect("a key"))), "\u{2325}\u{2325}", "a prefix is no part of it");
}

#[test]
fn a_command_has_the_double_tap_the_file_gave_it_and_none_by_default() {
    for row in ROWS {
        assert!(!edit::default_tokens(row, &KeysConfig::default()).iter().any(Token::is_double), "{} has no double tap of its own", row.id);
    }
    let keys = keys(&[("new-tab", &["cmd-t", "double-shift"])]);
    let row = row_of("new-tab").expect("a command");
    let tokens = edit::tokens_of(row, &keys);
    assert_eq!(tokens, [Token::parse("cmd-t").unwrap(), Token::Double(Tap::Shift)]);
    assert!(edit::is_changed(row, &keys));
    // What the file keeps of the list is the words, the double tap among them.
    assert_eq!(edit::stored(row, &KeysConfig::default(), &tokens), Some(vec!["cmd-t".to_string(), "double-shift".to_string()]));
    // The same list written twice is one, and putting the double tap away puts the table's keys back (the line leaves the file).
    assert_eq!(edit::with(&tokens, None, Token::Double(Tap::Shift)), tokens);
    let back = edit::without(&tokens, 1);
    assert_eq!(edit::stored(row, &KeysConfig::default(), &back), None);
}

#[test]
fn a_double_tap_is_what_the_window_listens_for_without_a_prefix() {
    let armed = Armed::of(&keys(&[("new-tab", &["cmd-t", "double-cmd"]), ("zoom-pane", &["double-alt"])]));
    assert!(armed.prefix.is_none() && armed.chains.is_empty());
    assert!(!armed.is_idle());
    assert_eq!(armed.double_of(Tap::Cmd).map(|row| row.id), Some("new-tab"));
    assert_eq!(armed.double_of(Tap::Alt).map(|row| row.id), Some("zoom-pane"));
    assert_eq!(armed.double_of(Tap::Shift), None);
    assert!(Armed::of(&KeysConfig::default()).is_idle(), "no prefix and no double tap: nothing is listened for");
    // A command that cannot be changed has none, whatever the file says: the page tells it, and the window does not listen.
    let fixed = ROWS.iter().find(|row| !row.rebindable).expect("some command is fixed");
    assert!(Armed::of(&keys(&[(fixed.id, &["double-cmd"])])).is_idle(), "{}", fixed.id);
}

#[test]
fn a_modifier_let_go_alone_is_a_tap_to_the_page_and_a_modifier_with_a_key_is_not() {
    for (key, tap) in [("platform", Tap::Cmd), ("alt", Tap::Alt), ("control", Tap::Ctrl), ("shift", Tap::Shift)] {
        assert_eq!(edit::hear(&lone(key), None), Heard::Tapped(tap), "{key}");
    }
    assert_eq!(edit::hear(&lone("function"), None), Heard::Waiting);
    assert_eq!(edit::hear(&lone("fn"), None), Heard::Waiting);
    // A chord is a chord: Command with a letter is not a tap of Command.
    let chord = Keystroke::parse("cmd-j").expect("a keystroke");
    assert!(matches!(edit::hear(&chord, None), Heard::Chord(_)));
}

#[test]
fn two_commands_with_one_double_tap_are_told_and_a_command_finds_who_has_it() {
    let both = keys(&[("new-tab", &["double-cmd"]), ("zoom-pane", &["double-cmd"])]);
    let lines = edit::problems(&both);
    assert!(lines.iter().any(|line| line.contains("New tab") && line.contains("Zoom pane") && line.contains("double tap of \u{2318}")), "{lines:?}");
    let clashes = edit::double_clashes(&both);
    assert_eq!(clashes.iter().map(|(a, b, tap)| (a.id, b.id, *tap)).collect::<Vec<_>>(), [("new-tab", "zoom-pane", Tap::Cmd)]);
    let (zoom, new_tab) = (row_of("zoom-pane").unwrap(), row_of("new-tab").unwrap());
    assert_eq!(edit::double_taken_by(&both, zoom, Tap::Cmd).map(|row| row.id), Some("new-tab"));
    assert_eq!(edit::double_taken_by(&both, new_tab, Tap::Cmd).map(|row| row.id), Some("zoom-pane"));
    assert_eq!(edit::double_taken_by(&both, zoom, Tap::Alt), None);
    let apart = keys(&[("new-tab", &["double-cmd"]), ("zoom-pane", &["double-alt"])]);
    assert!(edit::problems(&apart).is_empty(), "{:?}", edit::problems(&apart));
    assert!(edit::double_clashes(&apart).is_empty());
}

#[test]
fn a_double_tap_is_the_key_that_it_is_and_no_press_makes_it_another() {
    let (cmd, alt) = (Token::Double(Tap::Cmd), Token::Double(Tap::Alt));
    let press = Chord::parse("cmd-t").expect("a key");
    assert!(edit::runs_on(&cmd, &cmd, &press, None));
    assert!(!edit::runs_on(&cmd, &alt, &press, None));
    assert!(!edit::runs_on(&cmd, &Token::Chord(press.clone()), &press, None), "a double tap is not a chord, and the other way about");
    assert!(!edit::runs_on(&Token::Chord(press.clone()), &cmd, &press, None));
    assert_eq!(edit::same_token(&cmd), cmd);
    assert_eq!(edit::care(&cmd), None, "a modifier tapped costs the programs in a pane nothing");
}

#[test]
fn a_word_that_is_no_modifier_after_double_is_told_and_left_out() {
    let lines = edit::problems(&keys(&[("new-tab", &["cmd-t", "double-fn"])]));
    assert!(lines.iter().any(|line| line.contains("keys.new-tab") && line.contains("double-fn") && line.contains("left out")), "{lines:?}");
    assert_eq!(edit::tokens_of(row_of("new-tab").unwrap(), &keys(&[("new-tab", &["cmd-t", "double-fn"])])), [Token::parse("cmd-t").unwrap()]);
}

/// `build202_win_left_after_build199` x4: a tapped modifier is named as the keys of the system say it. A Mac draws its glyph and two of them for a double tap; a PC draws the word on the
/// cap, and `Double Shift` for two, where two words that run together would read as one.
#[test]
fn a_tapped_modifier_is_a_mac_s_glyph_and_a_pc_s_word_and_the_window_of_a_test_is_a_mac_s() {
    let mac = [(Tap::Cmd, "\u{2318}"), (Tap::Alt, "\u{2325}"), (Tap::Ctrl, "\u{2303}"), (Tap::Shift, "\u{21e7}")];
    let pc = [(Tap::Cmd, "Win"), (Tap::Alt, "Alt"), (Tap::Ctrl, "Ctrl"), (Tap::Shift, "Shift")];
    for ((tap, glyph), (same, word)) in mac.into_iter().zip(pc) {
        assert_eq!(tap, same);
        assert_eq!(tap.glyph_as(false), glyph, "a Mac draws the glyph of {tap:?}");
        assert_eq!(tap.glyph_as(true), word, "a PC draws the word of {tap:?}");
        assert_eq!(tap.glyph(), glyph, "the window of a test is a Mac's on every system");
        assert_eq!(tap.twice_as(false), format!("{glyph}{glyph}"), "{tap:?} twice, as a Mac draws it");
        assert_eq!(tap.twice_as(true), format!("Double {word}"), "{tap:?} twice, as a PC says it");
        assert_eq!(tap.twice(), tap.twice_as(false), "the window of a test is a Mac's on every system");
        assert_eq!(Token::Double(tap).glyphs(), format!("{glyph}{glyph}"), "the page draws a double tap as it always did");
    }
}
