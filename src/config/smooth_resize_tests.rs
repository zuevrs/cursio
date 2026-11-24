//! The key `[terminal] smooth_resize` (b3500): off until the file says on (a program is told every size its pane takes, as it always was), a yes or a no, a word that is neither is a mistake on its
//! own line and the rest of the file is kept, and the template names the key at its default in the table it belongs to. The reference's line for it is held in `reference_tests.rs`.

use super::*;

#[test]
fn a_file_that_says_nothing_tells_a_program_every_size_its_pane_takes() {
    assert!(!Config::default().terminal.smooth_resize);
    assert!(!Config::parse("").unwrap().terminal.smooth_resize);
    assert!(!Config::parse("[terminal]\nscrollback = 500\n").unwrap().terminal.smooth_resize, "the other keys of the table do not turn it on");
}

#[test]
fn smooth_resize_is_a_yes_or_a_no_and_a_word_is_a_mistake_on_its_own_line() {
    for (said, on) in [("true", true), ("false", false)] {
        let config = Config::parse(&format!("[terminal]\nsmooth_resize = {said}\n")).unwrap();
        assert_eq!(config.terminal.smooth_resize, on, "smooth_resize = {said}");
    }
    assert!(Config::parse("[terminal]\nsmooth_resize = \"yes\"\n").is_err(), "a word is not a yes or a no");
    assert!(Config::parse("[terminal]\nsmooth_resize = 1\n").is_err(), "and a number is not one either");
    // The file is kept with its other keys, and the mistake is told with the line it is on; the key itself is what a file that says nothing has.
    let text = "[terminal]\nscrollback = 777\nsmooth_resize = \"yes\"\ncopy_on_select = true\n";
    let (config, left_out) = Config::parse_keeping_the_good_keys(text).unwrap();
    assert_eq!((config.terminal.scrollback, config.terminal.copy_on_select, config.terminal.smooth_resize), (777, true, false));
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert_eq!(left_out[0].line, 3, "the line of the key that is left out: {left_out:?}");
    assert!(left_out[0].key.contains("smooth_resize"), "{left_out:?}");
}

#[test]
fn the_template_names_the_key_at_its_default_in_the_terminal_table_and_it_reads_back() {
    let line = "# smooth_resize = false";
    assert_eq!(TEMPLATE.lines().filter(|template| *template == line).count(), 1, "{line}");
    let config = Config::parse(&format!("[terminal]\n{}\n", &line[2..])).unwrap();
    assert!(!config.terminal.smooth_resize);
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).unwrap();
    assert!(at("# [terminal]") < at("# smooth_resize") && at("# display_p3") < at("# smooth_resize"));
    assert!(at("# smooth_resize") < at("# [window]"));
}
