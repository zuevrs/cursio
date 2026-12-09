//! The two keys that say the extended palette for one family of looks (`[terminal] extended_palette_dark` and `extended_palette_light`, b3499; Rex Beta has a switch for
//! the light themes and another for the dark ones): left out, each family follows `extended_palette`, which is what the one key has always meant; said, each is its own
//! family's word, whatever the first key says. A word is a mistake on its own line, the template names both at their defaults, and the reference says what they do.

use super::*;

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

fn families(text: &str) -> (bool, bool) {
    let config = Config::parse(text).unwrap();
    (config.terminal.extended_palette_for(true), config.terminal.extended_palette_for(false))
}

#[test]
fn a_file_that_says_neither_key_leaves_each_family_to_the_old_key() {
    let config = Config::parse("").unwrap();
    assert_eq!((config.terminal.extended_palette_dark, config.terminal.extended_palette_light), (None, None), "nothing is said for a family until the file says it");
    // MENDED to the new fact: the one key is on unless the file says off, so a file that says nothing makes both families wear the look's colours.
    assert_eq!(families(""), (true, true), "the look's own colours for both when nothing is said");
    assert_eq!(families("[terminal]\nextended_palette = true\n"), (true, true), "the old key is the word of both families, as it was");
    assert_eq!(families("[terminal]\nextended_palette = false\n"), (false, false), "a saved off keeps xterm's colours for both");
    assert_eq!(families("[terminal]\nscrollback = 500\n"), (true, true), "the other keys of the table do not turn it off");
}

#[test]
fn a_family_that_is_said_is_its_own_whatever_the_old_key_says() {
    assert_eq!(families("[terminal]\nextended_palette = false\nextended_palette_dark = true\n"), (true, false), "dark only");
    assert_eq!(families("[terminal]\nextended_palette = false\nextended_palette_light = true\n"), (false, true), "light only");
    assert_eq!(families("[terminal]\nextended_palette_dark = false\n"), (false, true), "dark taken out, and light stays at the default");
    assert_eq!(families("[terminal]\nextended_palette_light = false\n"), (true, false), "light taken out, and dark stays at the default");
    assert_eq!(families("[terminal]\nextended_palette = true\nextended_palette_light = false\n"), (true, false), "the old key on, light taken out");
    assert_eq!(families("[terminal]\nextended_palette = true\nextended_palette_dark = false\n"), (false, true), "and dark taken out");
    assert_eq!(families("[terminal]\nextended_palette = false\nextended_palette_dark = true\nextended_palette_light = true\n"), (true, true), "both said on, the old key off");
}

#[test]
fn each_key_is_a_yes_or_a_no_and_a_word_is_a_mistake_on_its_own_line() {
    for key in ["extended_palette_dark", "extended_palette_light"] {
        assert!(Config::parse(&format!("[terminal]\n{key} = \"yes\"\n")).is_err(), "{key}: a word is not a yes or a no");
        assert!(Config::parse(&format!("[terminal]\n{key} = 1\n")).is_err(), "{key}: and a number is not one either");
        let text = format!("[terminal]\nscrollback = 777\n{key} = \"yes\"\ncopy_on_select = true\n");
        let (config, left_out) = Config::parse_keeping_the_good_keys(&text).unwrap();
        assert_eq!((config.terminal.scrollback, config.terminal.copy_on_select), (777, true), "{key}: the file is kept with its other keys");
        assert!(config.terminal.extended_palette_for(true), "{key}: the word that is left out is not read, and the default (on) stands");
        assert_eq!(left_out.len(), 1, "{key}: {left_out:?}");
        assert_eq!(left_out[0].line, 3, "{key}: the line of the key that is left out: {left_out:?}");
        assert!(left_out[0].key.contains(key), "{left_out:?}");
    }
}

#[test]
fn the_template_names_both_keys_at_their_defaults_under_the_old_one_and_they_read_back() {
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).unwrap_or_else(|| panic!("the template has no line that begins {key:?}"));
    for line in ["# extended_palette_dark = true", "# extended_palette_light = true"] {
        assert_eq!(TEMPLATE.lines().filter(|template| *template == line).count(), 1, "{line}");
        let config = Config::parse(&format!("[terminal]\n{}\n", &line[2..])).unwrap();
        assert!(config.terminal.extended_palette_for(true) && config.terminal.extended_palette_for(false), "{line} is the default: both families on");
    }
    assert!(at("# extended_palette ") < at("# extended_palette_dark") && at("# extended_palette_dark") < at("# extended_palette_light"));
    assert!(at("# extended_palette_light") < at("# [window]"), "they stand in the terminal table");
}

#[test]
fn the_reference_says_what_the_two_keys_do_in_the_row_of_the_terminal_table() {
    let row = REFERENCE.lines().find(|line| line.starts_with("| `[terminal]` |")).expect("the table has a row for [terminal]");
    for word in ["`extended_palette_dark`", "`extended_palette_light`", "follows `extended_palette`", "the look in use", "`Enable extended palette`"] {
        assert!(row.contains(word), "the row of [terminal] in REFERENCE.md does not say {word}");
    }
}
