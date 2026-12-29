//! The three keys of Secure Keyboard Entry: `secure_keyboard_entry` (off), `auto_secure_input` (on) and `secure_input_indication` (on).
//! They are flat keys at the end of the file's top level, like `check_updates`, and the reference and the template say each.

use super::*;

#[test]
fn the_keys_are_off_on_and_on_and_a_file_that_says_nothing_has_those() {
    for config in [Config::default(), Config::parse("").unwrap(), Config::parse("theme = \"dark\"\n").unwrap()] {
        assert!(!config.secure_keyboard_entry, "kept on only when the person asks");
        assert!(config.auto_secure_input, "a password prompt is protected unless the person says not");
        assert!(config.secure_input_indication, "the lock shows unless the person says not");
    }
}

#[test]
fn each_key_is_read_as_a_yes_or_a_no_and_a_word_is_neither() {
    let flipped = Config::parse("secure_keyboard_entry = true\nauto_secure_input = false\nsecure_input_indication = false\n").unwrap();
    assert!(flipped.secure_keyboard_entry && !flipped.auto_secure_input && !flipped.secure_input_indication);
    for key in ["secure_keyboard_entry", "auto_secure_input", "secure_input_indication"] {
        assert!(Config::parse(&format!("{key} = \"yes\"")).is_err(), "{key}: a word is not a yes or a no");
        assert!(Config::parse(&format!("{key} = 1")).is_err(), "{key}: a number is not either");
    }
}

#[test]
fn the_keys_stand_beside_the_tables_and_leave_what_they_hold_as_it_was() {
    let both = Config::parse("secure_keyboard_entry = true\nauto_secure_input = false\n[terminal]\noption_as_meta = true\n").unwrap();
    assert!(both.secure_keyboard_entry && !both.auto_secure_input);
    assert!(both.terminal.option_as_meta, "the table after the keys is read as it was");
}

#[test]
fn the_template_says_each_key_at_its_default_before_its_first_table() {
    let first_table = TEMPLATE.lines().position(|line| line.starts_with("# [")).unwrap();
    for (key, default) in [("secure_keyboard_entry", "false"), ("auto_secure_input", "true"), ("secure_input_indication", "true")] {
        let wanted = format!("# {key} = {default}");
        let at = TEMPLATE.lines().position(|line| line == wanted).unwrap_or_else(|| panic!("the template has no line `{wanted}`"));
        assert!(at < first_table, "{key} is among the keys before the first table, where an uncommented line is a key of the file");
        assert!(!TEMPLATE.lines().any(|line| line.starts_with(key)), "{key}: nothing is written until a switch is pressed");
    }
    let lines: String = TEMPLATE
        .lines()
        .filter(|line| ["# secure_keyboard_entry", "# auto_secure_input", "# secure_input_indication"].iter().any(|key| line.starts_with(key)))
        .map(|line| format!("{}\n", &line[2..]))
        .collect();
    assert_eq!(lines.lines().count(), 3);
    let read = Config::parse(&lines).unwrap();
    assert_eq!(
        (read.secure_keyboard_entry, read.auto_secure_input, read.secure_input_indication),
        (false, true, true),
        "the template says what the defaults are"
    );
}

#[test]
fn the_reference_has_a_row_for_each_key_at_its_default() {
    let reference = crate::testkit::tree::read("docs/REFERENCE.md");
    for (key, default) in [("secure_keyboard_entry", "`false`"), ("auto_secure_input", "`true`"), ("secure_input_indication", "`true`")] {
        let row = reference
            .lines()
            .find(|line| line.starts_with(&format!("| `{key}` |")))
            .unwrap_or_else(|| panic!("docs/REFERENCE.md has no row for `{key}`"));
        assert!(row.contains(default), "{key}: the row says its default, {default}: {row}");
    }
}

#[test]
fn the_switches_of_settings_write_their_keys_once_and_they_are_read_back() {
    use crate::config_edit::{Pick, apply};
    for start in [TEMPLATE, "font_size = 14\n", ""] {
        let on = apply(start, &Pick::SecureKeyboardEntry(true).changes()).unwrap();
        assert!(Config::parse(&on).unwrap().secure_keyboard_entry, "{on}");
        assert_eq!(on.lines().filter(|line| line.starts_with("secure_keyboard_entry = ")).count(), 1, "{on}");
        let off = apply(&on, &Pick::SecureKeyboardEntry(false).changes()).unwrap();
        assert!(!Config::parse(&off).unwrap().secure_keyboard_entry, "{off}");
        assert_eq!(off.lines().filter(|line| line.starts_with("secure_keyboard_entry = ")).count(), 1, "{off}");
        let by_hand = apply(start, &Pick::AutoSecureInput(false).changes()).unwrap();
        assert!(!Config::parse(&by_hand).unwrap().auto_secure_input, "{by_hand}");
        assert_eq!(by_hand.lines().filter(|line| line.starts_with("auto_secure_input = ")).count(), 1, "{by_hand}");
        let back = apply(&by_hand, &Pick::AutoSecureInput(true).changes()).unwrap();
        assert!(Config::parse(&back).unwrap().auto_secure_input, "{back}");
        // The other keys are left as they were: the key that was not picked is not written.
        assert!(!by_hand.lines().any(|line| line.starts_with("secure_keyboard_entry = ")), "{by_hand}");
        assert!(!on.lines().any(|line| line.starts_with("auto_secure_input = ")), "{on}");
    }
}
