//! What a person's own window has until the file says for the list of what goes on (`EyeGroup::UNTIL_SAID`, `EACH_PROCESS_UNTIL_SAID`; his b4160): what needs the person first, with every
//! process of a tab shown. A key that the file says keeps its word, the menu of the funnel keeps both its lines (`workspace::activity_default_tests`), and the old words stay where a script
//! drives the window and in a unit test. The template and the reference name the same words. Every test here says which window it is with an `OwnWindow`: the environment is the whole
//! process's, tests run side by side, and a unit test is not a person's own window (`persons_own_window`).

use super::*;
use crate::config_edit::{Pick, apply};
use crate::testkit::scratch::Scratch;

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

/// What a file's text gives for the two keys, as the window that is held reads it: how the list is put in order, and whether a tab has a line for each process.
fn read(text: &str) -> (EyeGroup, bool) {
    let config = Config::parse(text).unwrap();
    (config.eye_group, config.activity_each_process)
}

/// The grouping by priority with every process shown, and the list as it was.
const NEW: (EyeGroup, bool) = (EyeGroup::NeedsYou, true);
const OLD: (EyeGroup, bool) = (EyeGroup::Session, false);

// His b4160: a new person gets the grouping by priority and every process shown. The two lines that set them are the two constants; these pins are the other half, so that a change of a word
// is a deliberate edit of this line too and not a quiet one that the template and the reference follow.
#[test]
fn the_two_words_that_a_persons_own_window_has_until_the_file_says_are_these() {
    assert_eq!(EyeGroup::UNTIL_SAID, EyeGroup::NeedsYou, "what needs the person first");
    const { assert!(EACH_PROCESS_UNTIL_SAID, "every process of a tab has its line") };
    // What each is by itself is the old way, which a window that a script drives has.
    assert_eq!(EyeGroup::default(), EyeGroup::Session);
    let _script = OwnWindow::scripted();
    assert_eq!(read(""), OLD);
}

#[test]
fn a_config_with_no_key_gives_a_persons_own_window_the_grouping_by_priority_with_every_process_shown() {
    let _own = OwnWindow::now();
    for text in ["", "theme = \"dark\"\n", "[terminal]\nscrollback = 5000\n", "activity_idle = true\n", "tabs = \"vertical\"\n", TEMPLATE] {
        assert_eq!(read(text), NEW, "{text:?}");
    }
    let default = Config::default();
    assert_eq!((default.eye_group, default.activity_each_process), NEW, "the defaults of the window are the same as a file that says nothing");
}

#[test]
fn a_person_with_no_file_or_with_a_file_that_is_not_toml_starts_with_the_same_two_words() {
    let _own = OwnWindow::now();
    let root = Scratch::new("activity-default-files");
    root.create();
    let (config, note) = Config::load_from(&root.join("missing.toml"));
    assert_eq!(note, None, "a file that is not there is normal: the first start of a person");
    assert_eq!((config.eye_group, config.activity_each_process), NEW);
    let broken = root.join("broken.toml");
    std::fs::write(&broken, "eye_group = [\n").unwrap();
    let (config, note) = Config::load_from(&broken);
    assert!(note.is_some(), "a file that is not TOML is told");
    assert_eq!((config.eye_group, config.activity_each_process), NEW, "and the window starts as it does with none");
}

#[test]
fn a_stored_choice_keeps_winning_and_the_other_key_takes_the_new_word() {
    let _own = OwnWindow::now();
    assert_eq!(read("eye_group = \"session\"\n"), (EyeGroup::Session, true), "the order of the sessions is kept; every process is shown");
    assert_eq!(read("activity_each_process = false\n"), (EyeGroup::NeedsYou, false), "the one row is kept; the list is by priority");
    assert_eq!(read("eye_group = \"session\"\nactivity_each_process = false\n"), OLD, "a file that says both keeps both");
    assert_eq!(read("eye_group = \"needs_you\"\nactivity_each_process = true\n"), NEW, "and a file that says the new words says them as well");
    assert_eq!(read("tabs = \"horizontal\"\neye_group = \"session\"\n[terminal]\nscrollback = 1\n").0, EyeGroup::Session, "among other keys and a table");
}

#[test]
fn a_choice_that_the_menu_and_the_switch_write_is_stored_as_a_word_even_when_it_is_the_old_one() {
    let _own = OwnWindow::now();
    for start in ["", TEMPLATE, "theme = \"dark\"\n"] {
        let text = apply(start, &Pick::EyeGroup(EyeGroup::Session).changes()).unwrap();
        assert_eq!(read(&text).0, EyeGroup::Session, "the order of the sessions, picked in the menu of the funnel, is a key of the file: {text}");
        assert!(text.contains("eye_group = \"session\""), "{text}");
        let text = apply(start, &Pick::ActivityEachProcess(false).changes()).unwrap();
        assert!(!read(&text).1, "the one row, picked on the Rail page, is a key of the file: {text}");
        assert!(text.contains("activity_each_process = false"), "{text}");
    }
}

#[test]
fn a_word_that_is_none_of_the_choices_is_left_out_and_reads_as_a_key_that_is_not_there() {
    let _own = OwnWindow::now();
    let (config, left_out) = Config::parse_keeping_the_good_keys("eye_group = \"priority\"\nactivity_each_process = \"always\"\ndensity = \"compact\"\n").unwrap();
    assert_eq!((config.eye_group, config.activity_each_process, config.density), (EyeGroup::NeedsYou, true, Density::Compact), "the good key is read, the two bad ones are as if not said");
    assert_eq!(left_out.len(), 2, "{left_out:?}");
}

#[test]
fn a_window_that_a_script_drives_and_a_unit_test_keep_the_order_of_the_sessions_and_the_one_row_as_they_always_were() {
    let _script = OwnWindow::scripted();
    for text in ["", "theme = \"dark\"\n", TEMPLATE] {
        assert_eq!(read(text), OLD, "{text:?}");
    }
    let default = Config::default();
    assert_eq!((default.eye_group, default.activity_each_process), OLD);
    // Nothing is held back from a file that asks: the new words are read here as anywhere.
    assert_eq!(read("eye_group = \"needs_you\"\nactivity_each_process = true\n"), NEW);
}

#[test]
fn the_template_names_the_word_a_persons_own_window_has_for_each_of_the_two_keys() {
    let _own = OwnWindow::now();
    let order = format!("# eye_group = \"{}\"", EyeGroup::UNTIL_SAID.word());
    let each = format!("# activity_each_process = {EACH_PROCESS_UNTIL_SAID}");
    for line in [&order, &each] {
        assert_eq!(TEMPLATE.lines().filter(|template| template == line).count(), 1, "the template does not say `{line}`");
    }
    for key in ["# eye_group = ", "# activity_each_process = "] {
        assert_eq!(TEMPLATE.lines().filter(|template| template.starts_with(key)).count(), 1, "one line for the key {key}, not two");
    }
    // What each line says reads back as the key itself, and is the word of the window.
    assert_eq!(Config::parse(&order[2..]).unwrap().eye_group, EyeGroup::UNTIL_SAID);
    assert!(Config::parse(&each[2..]).unwrap().activity_each_process);
    // Both keys stand in the top of the file, before the first table.
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).unwrap_or_else(|| panic!("the template has no line {key}"));
    assert!(at("# activity_each_process") < at("# [terminal]") && at("# eye_group") < at("# [terminal]"), "the keys are keys of the top, not of a table");
}

#[test]
fn the_reference_names_the_same_words_and_says_where_each_one_holds() {
    let row = |key: &str| REFERENCE.lines().find(|line| line.starts_with(&format!("| `{key}` |"))).unwrap_or_else(|| panic!("the table has a row for {key}"));
    let (order, each) = (row("eye_group"), row("activity_each_process"));
    assert!(order.starts_with(&format!("| `eye_group` | `\"{}\"` |", EyeGroup::UNTIL_SAID.word())), "{}", &order[..40]);
    assert!(each.starts_with(&format!("| `activity_each_process` | `{EACH_PROCESS_UNTIL_SAID}` |")), "{}", &each[..50]);
    for (key, line) in [("eye_group", order), ("activity_each_process", each)] {
        for word in ["window of your own", "`CURSIO_SCRIPT`"] {
            assert!(line.contains(word), "the row of {key} does not say {word}");
        }
    }
    assert!(order.contains("A file that says `session` keeps the order of the sessions"), "the row of eye_group says that a person's word holds");
    assert!(each.contains("A file that says `false` keeps the one row"), "and so does the row of activity_each_process");
}
