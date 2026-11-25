//! `computer_card`: whether a Thread shows the card of the windows that the agent looks at while it works with a computer (on unless the file says `false`). What the key says, that a default is not
//! written out, that a word it does not know is an error and never a quiet default, that the template names it, and what the Settings' pick writes. What a Thread does with it is
//! `chat_ui/window_tests/computer_card.rs`; the row is `settings_ui/window_tests/computer_card_row.rs`.
use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn the_card_is_shown_unless_the_file_says_it_is_off_and_a_default_is_not_written_out() {
    let default = Config::default();
    assert!(default.computer_card());
    assert_eq!(default.computer_card, None, "a default is not written out");
    assert!(Config::parse("").unwrap().computer_card(), "a file that says nothing is the same as on");
    assert!(Config::parse("computer_card = true").unwrap().computer_card());
    assert!(!Config::parse("computer_card = false").unwrap().computer_card());
    // The keys of the two cards that stick to the top say nothing of this one.
    assert!(Config::parse("sticky_prompt = false\nsticky_todos = false").unwrap().computer_card(), "the other cards' keys leave it alone");
}

#[test]
fn a_word_the_key_does_not_know_is_an_error_and_never_a_silent_default() {
    for bad in ["\"yes\"", "1", "\"\"", "\"off\""] {
        let file = format!("computer_card = {bad}");
        assert!(Config::parse(&file).is_err(), "{file}");
    }
}

#[test]
fn the_template_says_the_key_in_as_many_words_as_the_default_among_the_choices_of_a_thread() {
    let line: String = TEMPLATE.lines().filter(|line| line.starts_with("# computer_card")).map(|line| format!("{}\n", &line[2..])).collect();
    assert_eq!(line, "computer_card = true\n", "one line, a comment in the template");
    assert!(Config::parse(&line).is_ok(), "the template's line says it in as many words: {line}");
    assert!(!TEMPLATE.lines().any(|line| line.starts_with("computer_card ")), "nothing is written until a word is picked");
    let at = |key: &str| TEMPLATE.find(key).unwrap_or_else(|| panic!("{key} is in the template"));
    assert!(at("# sticky_todos") < at("# computer_card") && at("# computer_card") < at("# diff_view"), "it stands with the Thread's own choices");
}

#[test]
fn the_pick_of_the_settings_writes_the_key_once_and_it_is_read_back_and_the_cards_beside_it_keep_their_words() {
    for start in [TEMPLATE, ""] {
        for on in [true, false] {
            let written = apply(start, &Pick::ComputerCard(on).changes()).unwrap();
            assert_eq!(Config::parse(&written).unwrap().computer_card(), on, "{written}");
            assert_eq!(written.lines().filter(|line| line.starts_with("computer_card = ")).count(), 1, "{written}");
            // Another pick of the key changes its one line and adds none.
            let again = apply(&written, &Pick::ComputerCard(!on).changes()).unwrap();
            assert_eq!(Config::parse(&again).unwrap().computer_card(), !on, "{again}");
            assert_eq!(again.lines().filter(|line| line.starts_with("computer_card = ")).count(), 1, "{again}");
            // A pick of a card that sticks to the top leaves it as it was.
            let beside = apply(&written, &Pick::StickyTodos(!on).changes()).unwrap();
            let read = Config::parse(&beside).unwrap();
            assert_eq!((read.computer_card(), read.sticky_todos()), (on, !on), "{beside}");
        }
    }
}

#[test]
fn the_reference_has_a_row_for_the_key() {
    assert!(REFERENCE.contains("| `computer_card` |"), "docs/REFERENCE.md has a row for computer_card");
}
