//! The key `retry_failed_turns`: whether a Thread sends a turn again by itself when the service failed it before the agent said or did anything
//! (`acp::engine::retry`). On unless the file says `false`. Settings has no row for it (a Thread that failed sends the turn again on its own): the file is the
//! only place that turns it off, and a default is never written out.

use super::*;

#[test]
fn a_failed_turn_is_sent_again_unless_the_file_says_it_is_not() {
    assert!(Config::default().retry_failed_turns());
    assert_eq!(Config::default().retry_failed_turns, None, "a default is not written out");
    assert!(Config::parse("").unwrap().retry_failed_turns());
    assert!(Config::parse("retry_failed_turns = true").unwrap().retry_failed_turns());
    assert!(!Config::parse("retry_failed_turns = false").unwrap().retry_failed_turns());
    assert!(Config::parse("retry_failed_turns = \"no\"").is_err(), "a word is not a yes or a no");
    assert!(Config::parse("retry_failed_turns = 3").is_err());
}

#[test]
fn the_key_is_its_own_and_no_other_key_carries_it() {
    let off = Config::parse("retry_failed_turns = false").unwrap();
    assert!(off.show_thoughts() && off.checkpoints_in_chats(), "the switches beside it stay as they were");
    let others_off = Config::parse("show_thoughts = false").unwrap();
    assert!(others_off.retry_failed_turns(), "and it is not turned off by them");
}

#[test]
fn the_template_says_the_key_at_its_default_in_a_line_that_is_read_apart_from_the_tables_before_it() {
    let line: String = TEMPLATE.lines().filter(|line| line.starts_with("# retry_failed_turns")).map(|line| format!("{}\n", &line[2..])).collect();
    assert_eq!(line.lines().count(), 1);
    assert_eq!(Config::parse(&line).unwrap().retry_failed_turns, Some(true), "the template's line says it in as many words");
    assert!(Config::parse(TEMPLATE).unwrap().retry_failed_turns(), "the template's line is a comment: nothing is written until the person writes it");
    assert!(!TEMPLATE.lines().any(|line| line.starts_with("retry_failed_turns")));
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).unwrap();
    assert!(at("# hide_calls") < at("# retry_failed_turns") && at("# retry_failed_turns") < at("# diff_view"), "it stands after the other switches of the Threads");
}

#[test]
fn what_the_acp_program_reads_is_the_file_at_each_failure() {
    // `cursio acp` asks `options::retry_failed_turns_by_config` at each failure; the file it reads is the one `CURSIO_CONFIG` names.
    let dir = crate::testkit::scratch::dir("retry-turns-config");
    let path = dir.join("config.toml");
    std::fs::write(&path, "retry_failed_turns = false\n").unwrap();
    let off = Config::load_from(&path).0;
    assert!(!off.retry_failed_turns());
    std::fs::write(&path, "retry_failed_turns = true\n").unwrap();
    assert!(Config::load_from(&path).0.retry_failed_turns(), "a change of the file is seen by the next failure");
}
