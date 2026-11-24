//! The key `[terminal] display_p3` (b3498): on until the file says off (the window is drawn in the screen's own gamut, as it always was), a yes or a no, a word that is neither is a
//! mistake on its own line and the rest of the file is kept, and the template names the key at its default in the table it belongs to. The reference's line for it is held in
//! `reference_tests.rs`, with the other keys of the packs.

use super::*;

#[test]
fn a_file_that_says_nothing_leaves_the_window_in_the_screens_own_gamut() {
    assert!(Config::default().terminal.display_p3);
    assert!(Config::parse("").unwrap().terminal.display_p3);
    assert!(Config::parse("[terminal]\nscrollback = 500\n").unwrap().terminal.display_p3, "the other keys of the table do not turn it off");
}

#[test]
fn display_p3_is_a_yes_or_a_no_and_a_word_is_a_mistake_on_its_own_line() {
    for (said, on) in [("true", true), ("false", false)] {
        let config = Config::parse(&format!("[terminal]\ndisplay_p3 = {said}\n")).unwrap();
        assert_eq!(config.terminal.display_p3, on, "display_p3 = {said}");
    }
    assert!(Config::parse("[terminal]\ndisplay_p3 = \"no\"\n").is_err(), "a word is not a yes or a no");
    assert!(Config::parse("[terminal]\ndisplay_p3 = 0\n").is_err(), "and a number is not one either");
    // The file is kept with its other keys, and the mistake is told with the line it is on; the key itself is what a file that says nothing has.
    let text = "[terminal]\nscrollback = 777\ndisplay_p3 = \"no\"\ncopy_on_select = true\n";
    let (config, left_out) = Config::parse_keeping_the_good_keys(text).unwrap();
    assert_eq!((config.terminal.scrollback, config.terminal.copy_on_select, config.terminal.display_p3), (777, true, true));
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert_eq!(left_out[0].line, 3, "the line of the key that is left out: {left_out:?}");
    assert!(left_out[0].key.contains("display_p3"), "{left_out:?}");
}

#[test]
fn the_template_names_the_key_at_its_default_in_the_terminal_table_and_it_reads_back() {
    let line = "# display_p3 = true";
    assert_eq!(TEMPLATE.lines().filter(|template| *template == line).count(), 1, "{line}");
    let config = Config::parse(&format!("[terminal]\n{}\n", &line[2..])).unwrap();
    assert!(config.terminal.display_p3);
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).unwrap();
    assert!(at("# [terminal]") < at("# display_p3") && at("# extended_palette") < at("# display_p3"));
    assert!(at("# display_p3") < at("# [window]"));
}
