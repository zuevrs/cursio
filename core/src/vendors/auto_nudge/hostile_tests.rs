//! The line that a person typed to start Claude Code is read for the words it hands the program, and it may be of any size and shape: it is cut into words once, and a quote that never
//! closes or a backslash at the end of it is never a panic or a wait.

use super::*;
use crate::testkit::mutate::thread_cpu_time;
use std::time::Duration;

/// The most that a line of a megabyte or two may cost: it is read once, which is a few hundredths of a second even at the pace of a test build.
const MOST_CPU: Duration = Duration::from_secs(3);

#[test]
fn a_line_of_megabytes_is_cut_into_words_once_and_a_quote_that_never_closes_ends_with_the_text() {
    let line = "ab 'c d' \"e \\\" f\" g\\ h ".repeat(60_000);
    let begun = thread_cpu_time();
    let words = shell_words(&line);
    let cpu = thread_cpu_time().saturating_sub(begun);
    assert_eq!(words.len(), 240_000);
    assert_eq!(words[..4], ["ab", "c d", "e \" f", "g h"]);
    assert!(cpu < MOST_CPU, "{cpu:?}");
    let begun = thread_cpu_time();
    let open = shell_words(&format!("claude '{}", "x".repeat(2_000_000)));
    let cpu = thread_cpu_time().saturating_sub(begun);
    assert_eq!(open.len(), 2, "the words that there are, and the text of the quote that is open as the last");
    assert!(cpu < MOST_CPU, "{cpu:?}");
}

#[test]
fn a_nul_a_backslash_at_the_end_and_white_space_alone_are_words_or_none_and_never_a_panic() {
    assert_eq!(shell_words("a\0b c\0"), ["a\0b", "c\0"]);
    assert_eq!(shell_words("a\\"), ["a"], "a backslash with nothing after it takes nothing");
    assert!(shell_words(&" \t\r\n ".repeat(100_000)).is_empty());
    assert!(shell_words("").is_empty());
    assert_eq!(shell_words("''"), [""], "an empty quote is a word");
}
