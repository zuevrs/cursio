//! The key `[terminal] alt_click_moves_cursor` (b3631): on until the file says off (an Option-click at a prompt moves the cursor of the line), a yes or a no, a word that is neither is a mistake
//! on its own line and the rest of the file is kept, and the template names the key at its default in the table it belongs to. The reference's line for it is held in `reference_tests.rs`.

use super::*;

#[test]
fn a_file_that_says_nothing_has_the_click_move_the_cursor() {
    assert!(Config::default().terminal.alt_click_moves_cursor);
    assert!(Config::parse("").unwrap().terminal.alt_click_moves_cursor);
    assert!(Config::parse("[terminal]\nscrollback = 500\n").unwrap().terminal.alt_click_moves_cursor, "the other keys of the table do not turn it off");
}

#[test]
fn alt_click_moves_cursor_is_a_yes_or_a_no_and_a_word_is_a_mistake_on_its_own_line() {
    for (said, on) in [("true", true), ("false", false)] {
        let config = Config::parse(&format!("[terminal]\nalt_click_moves_cursor = {said}\n")).unwrap();
        assert_eq!(config.terminal.alt_click_moves_cursor, on, "alt_click_moves_cursor = {said}");
    }
    assert!(Config::parse("[terminal]\nalt_click_moves_cursor = \"yes\"\n").is_err(), "a word is not a yes or a no");
    assert!(Config::parse("[terminal]\nalt_click_moves_cursor = 1\n").is_err(), "and a number is not one either");
    // The file is kept with its other keys, and the mistake is told with the line it is on; the key itself is what a file that says nothing has.
    let text = "[terminal]\nscrollback = 777\nalt_click_moves_cursor = \"yes\"\ncopy_on_select = true\n";
    let (config, left_out) = Config::parse_keeping_the_good_keys(text).unwrap();
    assert_eq!((config.terminal.scrollback, config.terminal.copy_on_select, config.terminal.alt_click_moves_cursor), (777, true, true));
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert_eq!(left_out[0].line, 3, "the line of the key that is left out: {left_out:?}");
    assert!(left_out[0].key.contains("alt_click_moves_cursor"), "{left_out:?}");
}

#[test]
fn the_template_names_the_key_at_its_default_in_the_terminal_table_and_it_reads_back() {
    let line = "# alt_click_moves_cursor = true";
    assert_eq!(TEMPLATE.lines().filter(|template| *template == line).count(), 1, "{line}");
    let config = Config::parse(&format!("[terminal]\n{}\n", &line[2..])).unwrap();
    assert!(config.terminal.alt_click_moves_cursor);
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).unwrap();
    assert!(at("# [terminal]") < at("# alt_click_moves_cursor") && at("# smooth_resize") < at("# alt_click_moves_cursor"));
    assert!(at("# alt_click_moves_cursor") < at("# [window]"));
}
