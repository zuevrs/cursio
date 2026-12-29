//! The capture of the window in front in the file of the settings (b2604): a table of its own, `[capture]`, which is off until a person switches it on, with a key that is none of
//! the others' at the start. What the table is for, and what the key does, is `window_capture` and `Shell::capture_window`.

use super::*;

#[test]
fn the_capture_is_off_with_a_key_and_a_file_can_set_both() {
    for config in [Config::default(), Config::parse("").unwrap(), Config::parse("theme = \"dark\"\n").unwrap()] {
        assert!(!config.capture.enabled, "a picture of another app's window is taken only when the person asks for it");
        assert_eq!(config.capture.key, CAPTURE_KEY);
    }
    let on = Config::parse("[capture]\nenabled = true\nkey = \"ctrl-alt-o\"").unwrap();
    assert!(on.capture.enabled);
    assert_eq!(on.capture.key, "ctrl-alt-o");
    // A table that names one key leaves the other as it starts.
    let only_key = Config::parse("[capture]\nkey = \"ctrl-alt-o\"").unwrap();
    assert!(!only_key.capture.enabled, "a key alone does not switch it on");
    let only_on = Config::parse("[capture]\nenabled = true").unwrap();
    assert_eq!(only_on.capture.key, CAPTURE_KEY);
    assert!(Config::parse("[capture]\nenabled = 3").is_err());
    assert!(Config::parse("[capture]\nkey = 3").is_err());
}

#[test]
fn the_key_it_starts_with_is_ctrl_alt_w_and_not_the_frames() {
    assert_eq!(CAPTURE_KEY, "ctrl-alt-w");
    assert_ne!(CAPTURE_KEY, Config::default().region.key, "the frame of pointing at the screen has its own key");
}

#[test]
fn the_template_has_the_table_at_its_defaults_as_comments_so_that_nothing_is_written_until_a_switch_is_pressed() {
    let at = TEMPLATE.lines().position(|line| line == "# [capture]").expect("the template has the table");
    // Mended to the NEW fact (b2604, c): the table has a third key, `text`, the words of the window.
    let table: Vec<&str> = TEMPLATE.lines().skip(at).take(4).collect();
    assert_eq!(table, ["# [capture]", "# enabled = false", "# key = \"ctrl-alt-w\"", "# text = false"]);
    assert!(!TEMPLATE.lines().any(|line| line.starts_with("[capture]")), "nothing is written until a switch is pressed");
    let uncommented: String = table.iter().map(|line| format!("{}\n", &line[2..])).collect();
    assert_eq!(Config::parse(&uncommented).unwrap().capture, Config::default().capture, "the template says what the defaults are");
    // The words above the table say what it does and where it is switched on, and that nothing is sent.
    let words: String = TEMPLATE.lines().take(at).collect::<Vec<_>>().join("\n");
    let said = words.rsplit("\n\n").next().unwrap_or_default();
    for wanted in ["window in front", "Nothing is sent", "macOS permissions", "Accessibility"] {
        assert!(said.contains(wanted), "the words over the table say {wanted:?}: {said}");
    }
}

/// The hotkey reader is the window's, so this check is not made where there is no window (the session server on a far computer).
#[cfg(feature = "gui")]
#[test]
fn the_key_is_one_the_hotkey_reader_knows_and_no_other_default_has_it() {
    let defaults = Config::default();
    let key = crate::hotkey::parse(CAPTURE_KEY).unwrap();
    assert_eq!(key.describe(), "\u{2303}\u{2325}W");
    for other in [SHOW_KEY, defaults.voice.key.as_str(), ANSWER_KEY, defaults.region.key.as_str(), QUICK_KEY] {
        assert_ne!(crate::hotkey::parse(other).unwrap(), key, "{other}");
    }
    // Nor the keys of the rail's nine tiles (Control and Option with a digit) or the one that the template gives for the next agent that waits.
    for other in ["ctrl-alt-1", "ctrl-alt-5", "ctrl-alt-9", "ctrl-alt-n"] {
        assert_ne!(crate::hotkey::parse(other).unwrap(), key, "{other}");
    }
}

#[test]
fn the_reference_has_a_row_for_the_table() {
    let reference = crate::testkit::tree::read("docs/REFERENCE.md");
    let row = reference.lines().find(|line| line.starts_with("| `[capture]` |")).expect("REFERENCE.md has a row for [capture]");
    assert!(row.contains("`enabled`, `key`, `text`"), "{row}");
    assert!(row.contains("Nothing is sent") && row.contains("off until"), "{row}");
}

#[test]
fn the_words_of_the_window_are_off_until_asked_for_and_a_table_that_does_not_name_them_leaves_them_off() {
    for config in [Config::default(), Config::parse("").unwrap(), Config::parse("[capture]\nenabled = true").unwrap(), Config::parse("[capture]\nkey = \"ctrl-alt-o\"").unwrap()] {
        assert!(!config.capture.text, "the words of another app's window go along only when the person asks for them: {:?}", config.capture);
    }
    let on = Config::parse("[capture]\ntext = true").unwrap();
    assert!(on.capture.text && !on.capture.enabled, "the words are their own switch: asking for them does not switch the capture on");
    assert!(Config::parse("[capture]\ntext = \"yes\"").is_err());
}
