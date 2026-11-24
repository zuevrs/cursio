//! `project_order`: the order that the projects stand in in the list of the vertical tabs (`hand` unless the file says `recent` or `created`). What the key says, that a word it does not know is an error and never a quiet
//! default, what the template says of it and what the Settings' pick writes. What the list does with it is `workspace/project_order_tests.rs` and `sidebar/order_tests.rs`; the row is
//! `settings_ui/window_tests/project_order_row.rs`.
use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn the_order_is_by_hand_unless_the_file_says_another_word() {
    assert_eq!(Config::default().project_order, ProjectOrder::Hand);
    assert_eq!(Config::parse("").unwrap().project_order, ProjectOrder::Hand);
    for (word, order) in [("hand", ProjectOrder::Hand), ("recent", ProjectOrder::Recent), ("created", ProjectOrder::Created)] {
        assert_eq!(Config::parse(&format!("project_order = \"{word}\"")).unwrap().project_order, order, "{word}");
        assert_eq!(order.word(), word, "the word that the settings write is the word that the file reads");
    }
}

#[test]
fn a_word_the_key_does_not_know_is_an_error_and_never_a_silent_default() {
    for bad in ["project_order = \"newest\"", "project_order = \"Recent\"", "project_order = 1", "project_order = true", "project_order = \"\""] {
        assert!(Config::parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn the_template_says_the_key_in_as_many_words_as_the_default_beside_the_other_choices_of_the_list() {
    let line: String = TEMPLATE.lines().filter(|line| line.starts_with("# project_order")).map(|line| format!("{}\n", &line[2..])).collect();
    assert_eq!(line, "project_order = \"hand\"\n", "one line, a comment in the template");
    assert!(Config::parse(&line).is_ok(), "the template's line says it in as many words: {line}");
    assert!(!TEMPLATE.lines().any(|line| line.starts_with("project_order ")), "nothing is written until a word is picked");
    let at = |key: &str| TEMPLATE.find(key).unwrap_or_else(|| panic!("{key} is in the template"));
    assert!(at("# list_rows") < at("# project_order"), "it stands with the other choices of how the list is made");
}

#[test]
fn the_pick_of_the_settings_writes_its_key_once_and_it_is_read_back() {
    for start in [TEMPLATE, ""] {
        for order in [ProjectOrder::Recent, ProjectOrder::Created, ProjectOrder::Hand] {
            let text = apply(start, &Pick::ProjectOrder(order).changes()).unwrap();
            assert_eq!(Config::parse(&text).unwrap().project_order, order, "{text}");
            assert_eq!(text.lines().filter(|line| line.starts_with("project_order = ")).count(), 1, "{text}");
            let again = apply(&text, &Pick::ProjectOrder(ProjectOrder::Created).changes()).unwrap();
            assert_eq!(Config::parse(&again).unwrap().project_order, ProjectOrder::Created, "{again}");
            assert_eq!(again.lines().filter(|line| line.starts_with("project_order = ")).count(), 1, "{again}");
        }
    }
}

#[test]
fn the_keys_beside_it_keep_their_own_words_and_the_reference_has_a_row_for_the_key() {
    let config = Config::parse("project_order = \"created\"\nlist_rows = \"with_model\"\neye_group = \"needs_you\"").unwrap();
    assert_eq!(config.project_order, ProjectOrder::Created);
    assert_eq!(config.list_rows, ListRows::WithModel);
    assert_eq!(config.eye_group, EyeGroup::NeedsYou);
    assert!(REFERENCE.contains("| `project_order` |"), "docs/REFERENCE.md has a row for project_order");
}
