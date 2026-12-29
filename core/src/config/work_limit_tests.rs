//! The key `max_working_threads`: the most Threads that may work at once on this computer. Left out, or `0`, it is no limit, and a default is never written out.

use super::*;
use crate::config_edit::{Pick, apply};

#[test]
fn nothing_is_limited_unless_the_file_says_a_number() {
    assert_eq!(Config::default().max_working_threads, None, "a default is not written out");
    assert_eq!(Config::default().max_working_threads(), None);
    assert_eq!(Config::parse("").unwrap().max_working_threads(), None);
    assert_eq!(Config::parse("max_working_threads = 3").unwrap().max_working_threads(), Some(3));
}

#[test]
fn zero_is_no_limit_and_what_is_not_a_whole_number_is_refused() {
    assert_eq!(Config::parse("max_working_threads = 0").unwrap().max_working_threads(), None);
    assert!(Config::parse("max_working_threads = -1").is_err());
    assert!(Config::parse("max_working_threads = 1.5").is_err());
    assert!(Config::parse("max_working_threads = true").is_err());
    assert!(Config::parse("max_working_threads = \"3\"").is_err());
}

#[test]
fn the_template_says_the_key_at_no_limit_in_a_line_that_is_read_apart_from_the_tables_before_it() {
    let line: String = TEMPLATE.lines().filter(|line| line.starts_with("# max_working_threads")).map(|line| format!("{}\n", &line[2..])).collect();
    assert_eq!(line.lines().count(), 1);
    assert_eq!(Config::parse(&line).unwrap().max_working_threads, Some(0));
    assert_eq!(Config::parse(TEMPLATE).unwrap().max_working_threads(), None, "the template's line is a comment: nothing is limited until it is changed");
    assert!(!TEMPLATE.lines().any(|line| line.starts_with("max_working_threads")));
}

#[test]
fn the_template_says_what_is_counted_and_what_a_message_past_the_limit_does() {
    let said: String = TEMPLATE.lines().skip_while(|line| !line.contains("The most Threads that may work at once")).take(4).collect::<Vec<_>>().join("\n");
    for word in ["on this computer", "another computer counts for that one", "waits in its Thread's Queue", "Send now", "no limit"] {
        assert!(said.contains(word), "{word}: {said}");
    }
}

#[test]
fn the_stepper_of_settings_writes_the_number_and_takes_the_key_out_for_off() {
    for start in [TEMPLATE, "font_size = 14\n", ""] {
        let three = apply(start, &Pick::MostWorking(Some(3)).changes()).unwrap();
        assert_eq!(Config::parse(&three).unwrap().max_working_threads(), Some(3), "{three}");
        assert_eq!(three.lines().filter(|line| line.starts_with("max_working_threads = ")).count(), 1, "{three}");
        let two = apply(&three, &Pick::MostWorking(Some(2)).changes()).unwrap();
        assert_eq!(Config::parse(&two).unwrap().max_working_threads(), Some(2), "{two}");
        assert_eq!(two.lines().filter(|line| line.starts_with("max_working_threads = ")).count(), 1, "one line, changed, not added: {two}");
        let off = apply(&two, &Pick::MostWorking(None).changes()).unwrap();
        assert_eq!(Config::parse(&off).unwrap().max_working_threads(), None, "{off}");
        assert!(!off.lines().any(|line| line.starts_with("max_working_threads")), "off takes the key out and leaves the default unwritten: {off}");
    }
}
