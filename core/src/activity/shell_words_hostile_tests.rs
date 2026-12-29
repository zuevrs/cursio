//! The line of a shell that an agent sends is outside text, and it is read on the way to every row, pill and live line of the Thread: a line of megabytes, a quote that never closes, a
//! backslash at its end or a long chain of `cd` and assignments is read once and comes back, and never waits on itself.

use super::*;
use crate::testkit::mutate::thread_cpu_time;
use std::time::Duration;

/// The most that a line of a megabyte or two may cost: it is read once, which is a few hundredths of a second even at the pace of a test build.
const MOST_CPU: Duration = Duration::from_secs(3);

fn cpu_of(work: impl FnOnce()) -> Duration {
    let begun = thread_cpu_time();
    work();
    thread_cpu_time().saturating_sub(begun)
}

#[test]
fn a_line_of_megabytes_is_cut_into_its_words_once_and_a_quote_that_never_closes_has_none() {
    let line = "ab 'c d' \"e \\\" f\" g\\ h ".repeat(60_000);
    let cpu = cpu_of(|| {
        let words = shell_words(&line).expect("every quote in the line closes");
        assert_eq!(words.len(), 240_000);
        assert_eq!(words[..4], [("ab".to_string(), false), ("c d".to_string(), true), ("e \" f".to_string(), true), ("g h".to_string(), false)]);
    });
    assert!(cpu < MOST_CPU, "{cpu:?}");
    let open = format!("echo '{}", "x".repeat(2_000_000));
    let cpu = cpu_of(|| assert!(shell_words(&open).is_none(), "a quote that does not close has no words"));
    assert!(cpu < MOST_CPU, "{cpu:?}");
    let open = format!("echo \"{}\\", "x ".repeat(1_000_000));
    assert!(shell_words(&open).is_none(), "a backslash at the end of a double quote that does not close has no words");
}

#[test]
fn a_backslash_at_the_end_a_nul_and_a_line_of_white_space_are_words_or_none_and_never_a_panic() {
    assert!(shell_words("ls a\\").is_none(), "a backslash with nothing after it takes nothing");
    assert_eq!(shell_words("a\0b c\0").unwrap(), [("a\0b".to_string(), false), ("c\0".to_string(), false)]);
    assert!(shell_words(&" \t\r\n ".repeat(100_000)).unwrap().is_empty(), "white space alone has no words");
    assert!(shell_words("").unwrap().is_empty());
    assert_eq!(shell_words("''").unwrap(), [(String::new(), true)], "an empty quote is a word");
    assert_eq!(shell_words("a\r\nb").unwrap().len(), 2, "a line break is white space");
}

#[test]
fn a_chain_of_folders_and_assignments_before_a_command_is_read_once_and_the_command_comes_out() {
    let folders = format!("{}ls", "cd a && ".repeat(100_000));
    let cpu = cpu_of(|| assert_eq!(command_words(&folders), "ls"));
    assert!(cpu < MOST_CPU, "{cpu:?}");
    let assignments = format!("{}ls", "A=1 ".repeat(100_000));
    let cpu = cpu_of(|| assert_eq!(command_words(&assignments), "ls"));
    assert!(cpu < MOST_CPU, "{cpu:?}");
    let deep = format!("A={}1{}; ls", "$(".repeat(100_000), ")".repeat(100_000));
    let cpu = cpu_of(|| assert_eq!(command_words(&deep), "ls"));
    assert!(cpu < MOST_CPU, "{cpu:?}");
    let never_closed = format!("A={}1; ls", "$(".repeat(100_000));
    let cpu = cpu_of(|| assert_eq!(command_words(&never_closed), never_closed.as_str(), "an assignment that does not close is left whole"));
    assert!(cpu < MOST_CPU, "{cpu:?}");
    let wrappers = "sh -l -l -l -l -l -l -l -l -l -l ".repeat(30_000);
    let cpu = cpu_of(|| assert_eq!(command_words(&wrappers), wrappers.trim()));
    assert!(cpu < MOST_CPU, "{cpu:?}");
}
