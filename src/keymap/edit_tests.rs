//! The rules of editing the keys (`edit.rs`), with no window: which keys a command has now, what a recorded press can be, which keys cost a program
//! in a pane something, which two commands share a key, and what is wrong with a file. What the keymap itself says of a press (`taken_by`, and the
//! keys bound again) is `app/keys_edit_tests.rs`, which needs an app.

use super::chord::{Chord, Mods};
use super::edit::{self, Heard, Token};
use super::layout::{Fires, POSITIONS};
use super::layout_fixtures_tests::nine;
use super::table::row_of;
use super::taps::Tap;
use crate::config::KeysConfig;
use gpui_kit::{Keystroke, Modifiers};

fn keys(rows: &[(&str, &[&str])]) -> KeysConfig {
    KeysConfig { rows: rows.iter().map(|(id, words)| (id.to_string(), words.iter().map(|word| word.to_string()).collect())).collect(), ..KeysConfig::default() }
}

fn words(list: &[Token]) -> Vec<String> {
    list.iter().map(Token::unparse).collect()
}

fn press(text: &str) -> Keystroke {
    crate::testkit::keys::parse(text).unwrap_or_else(|error| panic!("{text}: {error}"))
}

fn alone(key: &str) -> Keystroke {
    Keystroke { modifiers: Modifiers::default(), key: key.to_string(), key_char: None }
}

fn chord(text: &str) -> Chord {
    Chord::parse(text).unwrap_or_else(|| panic!("{text} is not a chord"))
}

fn layout(name: &str) -> super::layout::Layout {
    nine().into_iter().find(|(who, _)| *who == name).unwrap_or_else(|| panic!("no layout {name}")).1
}

fn at(legend: &str) -> usize {
    POSITIONS.iter().position(|(_, one)| *one == legend).unwrap_or_else(|| panic!("no key {legend}"))
}

#[test]
fn a_command_has_the_keys_of_the_table_until_the_file_names_it() {
    let next = row_of("next-tab").unwrap();
    assert_eq!(words(&edit::tokens_of(next, &KeysConfig::default())), ["cmd-shift-]"]);
    // The file's list replaces the table's whole; the other commands are as they were.
    let given = keys(&[("next-tab", &["cmd-shift-x"])]);
    assert_eq!(words(&edit::tokens_of(next, &given)), ["cmd-shift-x"]);
    assert_eq!(words(&edit::tokens_of(row_of("previous-tab").unwrap(), &given)), ["cmd-shift-["]);
    // An empty list is a command with no key.
    assert!(edit::tokens_of(next, &keys(&[("next-tab", &[])])).is_empty());
}

#[test]
fn a_word_that_is_no_key_is_left_out_and_a_key_that_is_twice_is_once() {
    let next = row_of("next-tab").unwrap();
    let given = keys(&[("next-tab", &["cmd-shift-x", "banana", "cmd-shift-x", "shift-cmd-x", "alt-y"])]);
    assert_eq!(words(&edit::tokens_of(next, &given)), ["cmd-shift-x", "alt-y"]);
}

#[test]
fn a_key_that_the_system_owns_is_shown_and_never_changed() {
    let emoji = row_of("emoji-and-symbols").unwrap();
    assert!(!emoji.rebindable);
    let given = keys(&[("emoji-and-symbols", &["cmd-shift-x"])]);
    assert_eq!(words(&edit::tokens_of(emoji, &given)), ["ctrl-cmd-space"], "the file is not heard");
    assert!(!edit::is_changed(emoji, &given));
}

#[test]
fn a_file_that_spells_the_tables_keys_another_way_has_changed_nothing_and_stores_nothing() {
    let next = row_of("next-tab").unwrap();
    // New Thread has two keys; Next tab had two, Control-Tab being its second, until the list of recent agents took that one.
    let same = keys(&[("new-thread", &["cmd-n", "alt-cmd-n"])]);
    assert!(edit::is_changed(row_of("new-thread").unwrap(), &same), "the order is the table's too: a list in another order is a change");
    let spelled = keys(&[("next-tab", &["shift-cmd-]"]), ("recent-agents", &["control-tab"])]);
    assert!(!edit::is_changed(next, &spelled), "the same keys said with other words are not a change");
    assert!(!edit::is_changed(row_of("recent-agents").unwrap(), &spelled), "the same keys said with other words are not a change");
    let table = KeysConfig::default();
    let defaults = edit::default_tokens(next, &table);
    assert_eq!(edit::stored(next, &table, &defaults), None, "the table's own keys leave no line in the file");
    let one = vec![Token::parse("cmd-shift-x").unwrap()];
    assert_eq!(edit::stored(next, &table, &one), Some(vec!["cmd-shift-x".to_string()]));
    assert_eq!(edit::stored(next, &table, &[]), Some(Vec::new()), "no key at all is written as an empty list");
}

#[test]
fn a_key_is_put_in_place_of_another_or_added_and_never_twice() {
    let list = vec![Token::parse("cmd-a").unwrap(), Token::parse("cmd-b").unwrap()];
    let new = Token::parse("cmd-c").unwrap();
    assert_eq!(words(&edit::with(&list, Some(1), new.clone())), ["cmd-a", "cmd-c"]);
    assert_eq!(words(&edit::with(&list, None, new.clone())), ["cmd-a", "cmd-b", "cmd-c"]);
    assert_eq!(words(&edit::with(&list, Some(7), new)), ["cmd-a", "cmd-b", "cmd-c"], "a place that is not there adds");
    assert_eq!(words(&edit::with(&list, None, Token::parse("cmd-a").unwrap())), ["cmd-a", "cmd-b"], "the key it has already stays where it is");
    assert_eq!(words(&edit::without(&list, 0)), ["cmd-b"]);
    assert_eq!(words(&edit::without(&list, 5)), ["cmd-a", "cmd-b"]);
}

#[test]
fn the_page_hears_escape_backspace_and_a_lone_modifier_as_what_they_are() {
    assert_eq!(edit::hear(&press("escape"), None), Heard::Cancel);
    assert_eq!(edit::hear(&press("backspace"), None), Heard::Remove);
    assert_eq!(edit::hear(&press("delete"), None), Heard::Remove);
    // k6: Command, Option, Control and Shift let go alone are one tap (half of a double tap, which `taps` counts); the function key is nobody's.
    for (modifier, tap) in [("shift", Tap::Shift), ("control", Tap::Ctrl), ("alt", Tap::Alt), ("platform", Tap::Cmd)] {
        assert_eq!(edit::hear(&alone(modifier), None), Heard::Tapped(tap), "{modifier} alone is a tap and no key");
    }
    assert_eq!(edit::hear(&alone("function"), None), Heard::Waiting, "function alone is no key");
    // With a modifier they are keys: ⌘Esc and ⌘Backspace can be given to a command.
    assert_eq!(edit::hear(&press("cmd-escape"), None), Heard::Chord(chord("cmd-escape")));
    assert_eq!(edit::hear(&press("cmd-backspace"), None), Heard::Chord(chord("cmd-backspace")));
}

#[test]
fn a_plain_key_belongs_to_the_program_in_the_pane_and_cannot_be_a_shortcut() {
    for plain in ["a", "enter", "tab", "space", "shift-a", "shift-tab", "1", "up"] {
        assert!(matches!(edit::hear(&press(plain), None), Heard::Refused(_)), "{plain} would take a key from every program");
    }
    // A function key is none of a program's letters: it may stand alone, or with Shift.
    assert_eq!(edit::hear(&press("f5"), None), Heard::Chord(chord("f5")));
    assert_eq!(edit::hear(&press("shift-f10"), None), Heard::Chord(chord("shift-f10")));
    for held in ["cmd-t", "ctrl-b", "alt-x", "ctrl-shift-,"] {
        assert!(matches!(edit::hear(&press(held), None), Heard::Chord(_)), "{held} is a shortcut");
    }
}

/// AltGr is Control and Alt held together on a PC, and on a keyboard that has the key the press types a character (the `@` on the Q of a German one): Windows says it with the key that the press
/// sits on and the character in `key_char` (b4312). That press is the person's text and no chord of the letter, so the recorder does not make `ctrl-alt-q` of it, which would then take the `@` from
/// every program (rule 4 of `windows.rs` keeps the table clear of such chords). Where the same press types nothing, and on a Mac, whose Option types characters and whose chords of Option are
/// shortcuts, it is heard as it was.
#[test]
fn an_altgr_press_that_types_a_character_is_text_and_no_chord_of_the_letter_it_sits_on() {
    let typing = |source: &str, typed: &str| Keystroke { key_char: Some(typed.to_string()), ..press(source) };
    super::windows::as_a_pc(|| {
        for (source, typed) in [("ctrl-alt-q", "@"), ("ctrl-alt-e", "\u{20ac}"), ("ctrl-alt-l", "\u{142}"), ("ctrl-alt-7", "{")] {
            let heard = edit::hear(&typing(source, typed), None);
            assert!(matches!(heard, Heard::Refused(_)), "{source} types {typed} on a keyboard with AltGr, and is no shortcut: {heard:?}");
        }
        // The same press on a keyboard that types nothing there, or only a control character, is the chord that it names.
        assert_eq!(edit::hear(&press("ctrl-alt-q"), None), Heard::Chord(chord("ctrl-alt-q")));
        assert_eq!(edit::hear(&typing("ctrl-alt-q", "\u{11}"), None), Heard::Chord(chord("ctrl-alt-q")), "a control character is no text");
        // Alt alone, or Control alone, with a character is no AltGr.
        assert_eq!(edit::hear(&typing("alt-x", "x"), None), Heard::Chord(chord("alt-x")));
        assert_eq!(edit::hear(&typing("ctrl-shift-,", ","), None), Heard::Chord(chord("ctrl-shift-,")));
    });
    // A Mac has no AltGr: Option types characters and its chords are shortcuts.
    assert_eq!(edit::hear(&typing("alt-q", "\u{153}"), None), Heard::Chord(chord("alt-q")));
    assert_eq!(edit::hear(&typing("ctrl-alt-q", "@"), None), Heard::Chord(chord("ctrl-alt-q")));
}

#[test]
fn a_sign_that_shift_made_is_written_as_the_table_writes_it() {
    // GPUI names ⇧⌘] as `cmd-}`: Shift is spent on the sign. Recorded on a US keyboard, the chord is the table's own `cmd-shift-]`.
    let us = layout("US");
    assert_eq!(edit::hear(&press("cmd-}"), Some(&us)), Heard::Chord(chord("cmd-shift-]")));
    assert_eq!(edit::hear(&press("cmd-+"), Some(&us)), Heard::Chord(chord("cmd-shift-=")));
    assert_eq!(edit::hear(&press("cmd-!"), Some(&us)), Heard::Chord(chord("cmd-shift-1")));
    // The sign of a key that types it plain is that sign, and a letter is a letter.
    assert_eq!(edit::hear(&press("cmd-]"), Some(&us)), Heard::Chord(chord("cmd-]")));
    assert_eq!(edit::hear(&press("cmd-t"), Some(&us)), Heard::Chord(chord("cmd-t")));
    assert_eq!(edit::hear(&press("cmd-shift-p"), Some(&us)), Heard::Chord(chord("cmd-shift-p")), "Shift stays on a letter");
    // With no layout to ask it is as it arrived.
    assert_eq!(edit::hear(&press("cmd-}"), None), Heard::Chord(chord("cmd-}")));
}

#[test]
fn what_a_press_is_on_each_keyboard_is_the_chord_of_its_key_and_not_of_the_character() {
    // On a French keyboard the key that is `]` on a US one types `$` and, with Command and Shift, `*`: the press is Shift and the key that types `$`,
    // which is how every keyboard says it. A German keyboard types `+` on its own, so `cmd-+` there is not made with Shift and stays `cmd-+`.
    let french = layout("French AZERTY");
    let plain = french.delivered(at("]"), Mods { cmd: true, ..Mods::NONE });
    let shifted = french.delivered(at("]"), Mods { cmd: true, shift: true, ..Mods::NONE });
    assert_ne!(plain, shifted, "the key types another sign with Shift");
    let spelled = french.spelled(&shifted);
    assert!(spelled.mods.cmd && spelled.mods.shift, "{spelled:?}");
    let cmd_shift = Mods { cmd: true, shift: true, ..Mods::NONE };
    assert!(
        (0..POSITIONS.len()).any(|position| french.delivered(position, cmd_shift) == shifted && french.delivered(position, Mods { cmd: true, ..Mods::NONE }).key == spelled.key),
        "the sign it names is the plain sign of a key that makes this press with Shift: {spelled:?}"
    );
    let german = layout("German QWERTZ");
    let plus = german.delivered(at("]"), Mods { cmd: true, ..Mods::NONE });
    assert_eq!(german.spelled(&plus), plus, "a sign that is typed plain is that sign");
    // Every layout: a press with Shift spent is Shift and the key's plain sign, and a press made with nothing spent is itself.
    for (who, layout) in nine() {
        for position in 0..POSITIONS.len() {
            for mods in [Mods { cmd: true, ..Mods::NONE }, Mods { cmd: true, shift: true, ..Mods::NONE }] {
                let arrived = layout.delivered(position, mods);
                let spelled = layout.spelled(&arrived);
                assert_eq!(spelled.mods.cmd, arrived.mods.cmd, "{who}: the same Command");
                if spelled != arrived {
                    assert!(spelled.mods.shift && !arrived.mods.shift, "{who}: only a spent Shift is written out: {arrived:?} -> {spelled:?}");
                    // The chord that is written is fired by the very press that was heard (two keys may deliver one press, as the German `#` and
                    // `^` do under Command, and then it is the press that is the fact, not which of the two keys it was).
                    assert!(matches!(layout.fires(&spelled), Fires::Twin(ref twin) if *twin == arrived), "{who}: {spelled:?} is not fired by {arrived:?}: {:?}", layout.fires(&spelled));
                }
            }
        }
    }
}

#[test]
fn a_key_that_shells_and_editors_use_costs_a_sentence_and_the_others_cost_nothing() {
    for costly in ["ctrl-b", "ctrl-shift-x", "alt-f", "alt-shift-b"] {
        let said = edit::care(&Token::Chord(chord(costly))).unwrap_or_else(|| panic!("{costly} costs the programs a key"));
        assert!(said.contains(&chord(costly).glyphs()) && !said.ends_with('.'), "{said}");
    }
    for free in ["cmd-t", "cmd-shift-p", "alt-cmd-p", "ctrl-cmd-=", "ctrl-tab", "f5", "ctrl-cmd-space"] {
        assert_eq!(edit::care(&Token::Chord(chord(free))), None, "{free} takes nothing from a program that it does not already take");
    }
}

#[test]
fn the_default_keys_have_no_two_commands_on_one_key_where_both_can_be_pressed() {
    let clashes = edit::clashes(&KeysConfig::default());
    assert!(clashes.is_empty(), "{:?}", clashes.iter().map(|(a, b, key)| format!("{} and {} on {}", a.id, b.id, key.unparse())).collect::<Vec<_>>());
}

#[test]
fn contexts_overlap_where_one_is_inside_the_other() {
    assert!(edit::overlap("Workspace", "Terminal") && edit::overlap("Terminal", "Workspace"));
    assert!(edit::overlap("", "Settings") && edit::overlap("Workspace", ""));
    assert!(edit::overlap("Chat", crate::chat_ui::BAR_CONTEXT) && edit::overlap(crate::chat_ui::BAR_CONTEXT, "Workspace"));
    // The terminal and a Thread are not both in a pane, and the palette is not in either.
    assert!(!edit::overlap("Terminal", "Chat") && !edit::overlap("Terminal", "Palette") && !edit::overlap("Chat", "Palette"));
    assert!(!edit::overlap("Settings", "Workspace") && !edit::overlap("Welcome", "Settings"));
}

#[test]
fn a_file_that_gives_two_commands_one_key_is_told_so_and_a_sign_with_shift_is_the_shifted_sign() {
    let given = keys(&[("split-right", &["cmd-t"])]);
    let lines = edit::problems(&given);
    assert!(lines.iter().any(|line| line.contains("New tab") && line.contains("Split right") && line.contains("\u{2318}T")), "{lines:?}");
    // Shift and `]` and the sign `}` are one key as the keymap hears them.
    let apart = keys(&[("find", &["cmd-}"]), ("find-next", &["cmd-shift-]"])]);
    let clashes = edit::clashes(&apart);
    assert!(clashes.iter().any(|(a, b, _)| a.id == "find" && b.id == "find-next"), "{:?}", clashes.iter().map(|(a, b, _)| (a.id, b.id)).collect::<Vec<_>>());
    // Terminal and Thread keys on one chord are no clash: cmd-k is Clear screen in one and the palette in the other.
    let both = keys(&[("clear-screen", &["cmd-k"])]);
    assert!(edit::clashes(&both).is_empty());
}

#[test]
fn what_is_wrong_with_the_keys_of_a_file_is_said_in_a_line_each_and_the_rest_still_works() {
    let mut given = keys(&[
        ("new-tabs", &["cmd-t"]),
        ("zzz-nothing-like-it", &["cmd-t"]),
        ("emoji-and-symbols", &["cmd-x"]),
        ("find", &["cmd-f", "cmd-shfit-f"]),
    ]);
    given.prefix = Some("ctrl-banana".to_string());
    given.problems.push("keys.hide is not a chord or a list of chords: it keeps the keys Cursio gives it".to_string());
    let lines = edit::problems(&given);
    assert!(lines.iter().any(|line| line == "keys.new-tabs is not a command (did you mean new-tab?)"), "{lines:?}");
    assert!(lines.iter().any(|line| line == "keys.zzz-nothing-like-it is not a command: it is left out"), "{lines:?}");
    assert!(lines.iter().any(|line| line == "keys.emoji-and-symbols is the system's own and keeps its key"), "{lines:?}");
    assert!(lines.iter().any(|line| line.starts_with("keys.find: \"cmd-shfit-f\" is not a key")), "{lines:?}");
    assert!(lines.iter().any(|line| line.starts_with("keymap_prefix: \"ctrl-banana\" is not a key")), "{lines:?}");
    assert!(lines.iter().any(|line| line.starts_with("keys.hide is not a chord")), "what the reader of the file said comes first: {lines:?}");
    assert!(edit::problems(&KeysConfig::default()).is_empty(), "a file with nothing in it has nothing wrong");
}
