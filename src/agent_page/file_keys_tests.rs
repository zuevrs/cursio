//! The rows of the keys of Cursor Agent's and pi's own files that the page changes (`file_keys`): which agents have rows, what each says where the file sets the key, does not, holds
//! something else, cannot be read or cannot be written, and that a key which a card marks as written is a row, either of Codex's start rows or of these: a card cannot mark a key that no
//! row draws.

use super::file_keys::*;
use super::starts::{Source, WRITES_FILE_OF};
use crate::agent_sheet::{Held, Setting};
use crate::vendors::VendorId;
use crate::vendors::settings_sheet::KeyKind;

const FILE: &str = "~/.agent/settings.json";

/// What the file holds at the key `id` of the card, as the sheet reads it.
fn setting(card: VendorId, id: &str, held: Held, shown: Option<&str>) -> Setting {
    let key = card.spec().settings_sheet.expect("a card with a sheet").keys.iter().find(|key| key.id == id).copied().expect("a key of the card");
    Setting { key, shown: shown.map(str::to_string), held }
}

fn row_of(card: VendorId, id: &str, file: &[Setting], can_write: bool, unreadable: Option<&str>) -> KeyRow {
    rows(card, file, Some(FILE), can_write, unreadable).into_iter().find(|row| row.id == id).unwrap_or_else(|| panic!("{card:?} has a row for {id}"))
}

fn written_ids(card: VendorId) -> Vec<&'static str> {
    card.spec().settings_sheet.map_or_else(Vec::new, |sheet| sheet.keys.iter().filter(|key| key.kind.is_written()).map(|key| key.id).collect())
}

#[test]
fn cursor_and_pi_have_the_rows_of_the_keys_that_their_cards_mark_as_written_and_no_other_agent_has_one() {
    for &card in crate::testkit::vendors::all() {
        let made: Vec<&str> = rows(card, &[], Some(FILE), true, None).iter().map(|row| row.id).collect();
        if FILE_KEYS_OF.contains(&card) {
            assert_eq!(made, written_ids(card), "{card:?}: a row for each key that the card marks as written, in the order of the card");
        } else {
            assert!(made.is_empty(), "{card:?} has no rows of keys: {made:?}");
        }
    }
    assert_eq!(rows(VendorId::Cursor, &[], None, true, None).iter().map(|row| row.id).collect::<Vec<_>>(), ["vim", "thinking", "line_numbers"]);
    assert_eq!(rows(VendorId::Pi, &[], None, true, None).iter().map(|row| row.id).collect::<Vec<_>>(), ["theme", "hide_thinking"]);
}

#[test]
fn a_card_cannot_mark_a_key_as_written_that_no_row_draws() {
    for &card in crate::testkit::vendors::all() {
        let written = written_ids(card);
        assert!(written.is_empty() || card == WRITES_FILE_OF || FILE_KEYS_OF.contains(&card), "{card:?} marks {written:?} as written and no row of the page draws them");
        // Codex's keys are the start rows': none of them is a row here.
        if card == WRITES_FILE_OF {
            assert!(rows(card, &[], Some(FILE), true, None).is_empty());
        }
    }
}

#[test]
fn every_key_of_a_row_has_words_of_its_own_and_the_words_name_the_agent_and_nothing_of_a_file() {
    for card in FILE_KEYS_OF {
        let secret = "hunter2-token";
        for row in rows(card, &[], Some(FILE), true, None) {
            assert!(!row.title.is_empty() && !row.about.is_empty(), "{card:?} {}", row.id);
            assert!(row.about.contains(card.spec().display_name), "{card:?} {}: the line says whose own screen it is: {}", row.id, row.about);
            assert!(!row.about.contains(secret) && !row.title.contains(secret));
        }
    }
}

#[test]
fn a_switch_that_the_file_does_not_set_is_off_and_the_agents_own_default() {
    let thinking = row_of(VendorId::Cursor, "thinking", &[], true, None);
    assert_eq!(thinking.control, Control::Switch { on: false });
    assert_eq!(thinking.source, Source::OwnDefault);
    assert!(thinking.can_press());
    // A key that the file holds as null is not set either (the reader says `Unset` for it).
    let vim = row_of(VendorId::Cursor, "vim", &[setting(VendorId::Cursor, "vim", Held::Unset, None)], true, None);
    assert_eq!((vim.control, vim.source), (Control::Switch { on: false }, Source::OwnDefault));
    let numbers = row_of(VendorId::Cursor, "line_numbers", &[], true, None);
    assert_eq!((numbers.control, numbers.source), (Control::Switch { on: false }, Source::OwnDefault));
}

#[test]
fn a_switch_that_the_file_sets_stands_where_the_file_says_and_the_row_says_the_file() {
    for (flag, shown) in [(true, "On"), (false, "Off")] {
        let file = [setting(VendorId::Cursor, "vim", Held::Flag(flag), Some(shown))];
        let row = row_of(VendorId::Cursor, "vim", &file, true, None);
        assert_eq!(row.control, Control::Switch { on: flag });
        assert_eq!(row.source, Source::SavedInFile(FILE.to_string()));
    }
    // The other key of the card is not moved by the one that the file sets.
    let file = [setting(VendorId::Cursor, "vim", Held::Flag(true), Some("On"))];
    assert_eq!(row_of(VendorId::Cursor, "thinking", &file, true, None).control, Control::Switch { on: false });
    let hide = row_of(VendorId::Pi, "hide_thinking", &[setting(VendorId::Pi, "hide_thinking", Held::Flag(true), Some("On"))], true, None);
    assert_eq!(hide.control, Control::Switch { on: true });
}

#[test]
fn a_switch_whose_key_holds_something_that_is_neither_side_is_said_as_the_file_spells_it_and_is_not_pressed() {
    let file = [setting(VendorId::Cursor, "vim", Held::Other, Some("yes"))];
    let row = row_of(VendorId::Cursor, "vim", &file, true, None);
    assert_eq!(row.control, Control::Said { words: "yes".to_string() });
    assert_eq!(row.source, Source::SavedInFile(FILE.to_string()));
    assert!(!row.can_press(), "a press would write over what the person put there");
}

#[test]
fn the_theme_of_pi_is_a_menu_with_the_default_first_and_the_word_that_the_file_holds_lit() {
    let unset = row_of(VendorId::Pi, "theme", &[], true, None);
    let Control::Menu { choices, lit, stands } = &unset.control else { panic!("a menu: {unset:?}") };
    assert_eq!(choices.iter().map(|choice| choice.value.as_deref()).collect::<Vec<_>>(), [None, Some("system"), Some("dark"), Some("light")]);
    assert_eq!((*lit, stands.as_str(), &unset.source), (Some(0), "", &Source::OwnDefault));
    for (word, at) in [("system", 1), ("dark", 2), ("light", 3)] {
        let file = [setting(VendorId::Pi, "theme", Held::Word(word_of(word)), Some(word))];
        let row = row_of(VendorId::Pi, "theme", &file, true, None);
        let Control::Menu { lit, stands, .. } = &row.control else { panic!("a menu: {row:?}") };
        assert_eq!((*lit, stands.as_str()), (Some(at), ""), "{word}");
        assert_eq!(row.source, Source::SavedInFile(FILE.to_string()));
    }
}

/// The word of the card that is spelled `word`: `Held::Word` holds the card's own `'static` word.
fn word_of(word: &str) -> &'static str {
    let KeyKind::Pick(pick) = VendorId::Pi.spec().settings_sheet.expect("a sheet").keys.iter().find(|key| key.id == "theme").expect("theme").kind else { panic!("theme is a pick") };
    pick.words.iter().find(|candidate| candidate.value == word).expect("a word of the card").value
}

#[test]
fn a_theme_of_a_persons_own_is_shown_as_the_file_spells_it_lights_no_entry_and_a_pick_may_still_replace_it() {
    let file = [setting(VendorId::Pi, "theme", Held::Other, Some("my-theme"))];
    let row = row_of(VendorId::Pi, "theme", &file, true, None);
    let Control::Menu { lit, stands, choices } = &row.control else { panic!("a menu: {row:?}") };
    assert_eq!((*lit, stands.as_str(), choices.len()), (None, "my-theme", 4));
    assert!(row.can_press());
}

#[test]
fn a_file_that_cannot_be_read_says_unknown_and_why_and_offers_nothing_to_press() {
    for (card, id) in [(VendorId::Cursor, "vim"), (VendorId::Cursor, "thinking"), (VendorId::Cursor, "line_numbers"), (VendorId::Pi, "theme"), (VendorId::Pi, "hide_thinking")] {
        // Even where the sheet holds a value from an earlier read, a file that cannot be read now says nothing of it.
        let file = [setting(card, id, Held::Unset, None)];
        let row = row_of(card, id, &file, true, Some("It is not valid JSON"));
        assert_eq!(row.control, Control::Said { words: "Unknown".to_string() }, "{card:?} {id}");
        assert_eq!(row.source, Source::Unreadable(FILE.to_string(), "It is not valid JSON".to_string()));
        assert!(!row.can_press());
    }
}

#[test]
fn a_file_that_cannot_be_written_now_says_what_it_holds_and_offers_nothing_to_press() {
    // Its folder is not there: nothing is made for a key.
    let off = row_of(VendorId::Cursor, "vim", &[], false, None);
    assert_eq!(off.control, Control::Said { words: "Off".to_string() });
    let on = row_of(VendorId::Cursor, "vim", &[setting(VendorId::Cursor, "vim", Held::Flag(true), Some("On"))], false, None);
    assert_eq!(on.control, Control::Said { words: "On".to_string() });
    let theme = row_of(VendorId::Pi, "theme", &[setting(VendorId::Pi, "theme", Held::Other, Some("my-theme"))], false, None);
    assert_eq!(theme.control, Control::Said { words: "my-theme".to_string() });
    let own = row_of(VendorId::Pi, "theme", &[], false, None);
    assert_eq!(own.control, Control::Said { words: "Default".to_string() });
    assert!(!on.can_press() && !theme.can_press() && !own.can_press());
}
