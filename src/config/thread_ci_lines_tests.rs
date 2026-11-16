//! The key `thread_ci_lines`: whether a Thread says in one quiet line how the checks of its agent's pull request ended (`chat::CiLine`). On unless
//! the file says `false`, written by nothing (there is no switch for it in the settings), and a default is never written out.

use super::*;

#[test]
fn the_line_of_the_checks_is_on_unless_the_file_says_it_is_not() {
    assert!(Config::default().thread_ci_lines());
    assert_eq!(Config::default().thread_ci_lines, None, "a default is not written out");
    assert!(Config::parse("").unwrap().thread_ci_lines());
    assert!(Config::parse("thread_ci_lines = true").unwrap().thread_ci_lines());
    assert!(!Config::parse("thread_ci_lines = false").unwrap().thread_ci_lines());
    assert!(Config::parse("thread_ci_lines = \"no\"").is_err(), "a word is not a yes or a no");
    assert!(Config::parse("thread_ci_lines = 3").is_err());
}

#[test]
fn the_key_is_its_own_and_no_other_switch_of_the_threads_carries_it() {
    let off = Config::parse("thread_ci_lines = false").unwrap();
    assert!(off.new_page() && off.show_thoughts() && off.retry_failed_turns(), "the switches beside it stay as they were");
    let others_off = Config::parse("new_page = false\nshow_thoughts = false\nretry_failed_turns = false").unwrap();
    assert!(others_off.thread_ci_lines(), "and it is not turned off by them");
}

#[test]
fn the_template_says_the_key_at_its_default_in_a_line_that_is_read_apart_from_the_tables_before_it() {
    let line: String = TEMPLATE.lines().filter(|line| line.starts_with("# thread_ci_lines")).map(|line| format!("{}\n", &line[2..])).collect();
    assert_eq!(line.lines().count(), 1);
    assert_eq!(Config::parse(&line).unwrap().thread_ci_lines, Some(true), "the template's line says it in as many words");
    assert!(Config::parse(TEMPLATE).unwrap().thread_ci_lines(), "the template's line is a comment: nothing is written until a person writes it");
    assert!(!TEMPLATE.lines().any(|line| line.starts_with("thread_ci_lines")));
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).unwrap();
    assert!(at("# retry_failed_turns") < at("# thread_ci_lines") && at("# thread_ci_lines") < at("# diff_view"), "it stands after the other switches of the Threads");
}
