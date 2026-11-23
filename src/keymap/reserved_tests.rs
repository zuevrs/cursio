//! The chords that the system keeps (`reserved.rs`, b3550): the list is data, so these are the guards of its shape, of who is told and who is not, and of the
//! sentence. What the Keyboard page does with it is read in `settings_ui/window_tests/keyboard_reserved.rs`.

use super::chord::Chord;
use super::edit::Token;
use super::reserved::{care, listed, owner_in, owner_of};
use super::table::ROWS;
use super::windows::as_a_pc;

fn chord(words: &str) -> Chord {
    Chord::parse(words).unwrap_or_else(|| panic!("{words} is no chord"))
}

#[test]
fn every_chord_of_the_list_is_written_as_the_keymap_writes_it_once_and_has_an_owner() {
    let mut seen: Vec<&str> = Vec::new();
    for (words, owner) in listed() {
        assert_eq!(chord(words).unparse(), words, "{words} is written another way by the keymap");
        assert!(!owner.trim().is_empty(), "{words} has no owner");
        assert!(!seen.contains(&words), "{words} is there twice");
        seen.push(words);
    }
    assert!(seen.len() >= 10, "{} chords: the list is a list", seen.len());
}

#[test]
fn a_chord_that_the_system_keeps_has_its_owner_whatever_order_its_keys_are_written_in_and_a_free_one_has_none() {
    assert_eq!(owner_in(false, &chord("cmd-space")), Some("Spotlight"));
    assert_eq!(owner_in(false, &chord("ctrl-cmd-q")), Some("locking the screen"));
    assert_eq!(owner_in(false, &chord("cmd-tab")), Some("switching between apps"));
    // `cmd-alt-escape` and `alt-cmd-escape` are one chord.
    assert_eq!(owner_in(false, &chord("cmd-alt-escape")), Some("Force Quit"));
    assert_eq!(owner_in(false, &chord("alt-cmd-escape")), Some("Force Quit"));
    // The chords of an app's own menu (Hide, Quit, Full Screen) are asked of the window, and the ones that nothing holds are free.
    for free in ["cmd-h", "cmd-q", "ctrl-cmd-f", "cmd-shift-u", "alt-cmd-j", "ctrl-shift-,"] {
        assert_eq!(owner_in(false, &chord(free)), None, "{free}");
    }
}

#[test]
fn a_pc_has_no_list_and_a_window_of_a_pc_is_told_of_nothing() {
    for (words, _) in listed() {
        assert_eq!(owner_in(true, &chord(words)), None, "{words}");
    }
    as_a_pc(|| assert_eq!(owner_of(&chord("cmd-space")), None, "the window is on a PC: nothing is the Mac's to keep"));
    assert_eq!(owner_of(&chord("cmd-space")), Some("Spotlight"), "and on a Mac it is");
}

#[test]
fn no_command_of_the_table_has_a_chord_that_the_system_keeps_so_the_defaults_never_warn() {
    for row in ROWS {
        for bind in row.binds {
            for words in bind.chords {
                let Some(chord) = Chord::parse(words) else { continue };
                assert_eq!(owner_in(false, &chord), None, "{}: {words} is a chord that the system keeps", row.id);
            }
        }
    }
}

#[test]
fn the_sentence_names_the_key_and_the_owner_for_a_chord_and_for_the_first_chord_of_a_sequence_and_for_nothing_else() {
    let said = care(&Token::Chord(chord("cmd-space"))).expect("Command-Space is the system's");
    assert!(said.contains("Spotlight") && said.contains('\u{2318}') && said.contains("macOS"), "{said}");
    // The system takes the first key of a sequence before the sequence is heard.
    let sequence = Token::parse("cmd-space>g").expect("a sequence");
    assert!(care(&sequence).is_some_and(|said| said.contains("Spotlight")), "{:?}", care(&sequence));
    // A free chord, a sequence that starts free and a key after the prefix say nothing here.
    assert_eq!(care(&Token::Chord(chord("alt-cmd-j"))), None);
    assert_eq!(care(&Token::parse("cmd-k>cmd-space").expect("a sequence")), None, "only the first key is the system's to take");
}
