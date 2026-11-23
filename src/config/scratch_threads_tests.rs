//! `scratch_threads`: whether a Thread that is started where no project is (the home folder, or no folder at all) works in a folder of its own under the scratch folder of the
//! data folder. Said by the file when it says it; when it does not, a person's own window has it on and a window that a script drives, or a unit test, has it off. A yes or a no and
//! nothing else; the template names it at its default; the reference says what it does and what it does not do.

use super::*;

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn what_the_file_does_not_say_is_on_in_a_persons_window_and_off_in_a_script_and_what_it_says_is_what_it_says() {
    assert_eq!(Config::default().scratch_threads, None, "the file's own words are the only thing that is stored");
    let own = OwnWindow::now();
    assert!(Config::default().scratch_threads(), "a person's own window gives each Thread a folder");
    assert!(!Config::parse("scratch_threads = false\n").unwrap().scratch_threads(), "unless the file says no");
    drop(own);
    let _script = OwnWindow::scripted();
    assert!(!Config::default().scratch_threads(), "a window that a script drives, and a unit test, start where they always did");
    assert!(Config::parse("scratch_threads = true\n").unwrap().scratch_threads(), "unless the file says yes");
}

#[test]
fn only_a_yes_or_a_no_is_read_and_a_word_that_is_not_one_is_a_mistake_of_the_file_with_the_rest_kept() {
    for word in ["\"yes\"", "\"on\"", "1", "\"\""] {
        assert!(Config::parse(&format!("scratch_threads = {word}")).is_err(), "{word}");
    }
    let text = "tabs = \"vertical\"\nscratch_threads = \"yes\"\ndensity = \"compact\"\n";
    let (config, left_out) = Config::parse_keeping_the_good_keys(text).unwrap();
    assert_eq!((config.tabs, config.density, config.scratch_threads), (TabsLayout::Vertical, Density::Compact, None));
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert_eq!(left_out[0].line, 2);
    assert!(left_out[0].key.contains("scratch_threads"), "{left_out:?}");
}

#[test]
fn the_template_names_the_key_among_the_keys_at_the_top_and_the_reference_says_what_it_does() {
    let line = "# scratch_threads = true";
    assert_eq!(TEMPLATE.lines().filter(|template| *template == line).count(), 1, "{line}");
    assert!(Config::parse(&line[2..]).unwrap().scratch_threads == Some(true));
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).unwrap();
    assert!(at("# scratch_threads") < at("# [terminal]"), "it is a key of the top, not of a table");
    let row = REFERENCE.lines().find(|line| line.starts_with("| `scratch_threads` |")).expect("the table has a row for scratch_threads");
    for word in ["home folder", "Turn into project", "scratch", "nothing is written in it", "a window that a script drives"] {
        assert!(row.contains(word), "the row of scratch_threads in REFERENCE.md does not say {word}");
    }
}
