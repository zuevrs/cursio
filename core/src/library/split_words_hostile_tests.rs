//! The form of the Library takes a server's command as one line that a person types or pastes, and the line may be of any size and shape: it is cut into words once, and a quote that
//! never closes is told so and is never a panic or a wait.

use super::*;
use crate::testkit::mutate::thread_cpu_time;
use std::time::Duration;

/// The most that a line of a megabyte or two may cost: it is read once, which is a few hundredths of a second even at the pace of a test build.
const MOST_CPU: Duration = Duration::from_secs(3);

#[test]
fn a_line_of_megabytes_is_cut_into_words_once_and_a_quote_that_never_closes_is_told_so() {
    let line = "npx -y 'a b' \"c \\\" d\" e ".repeat(60_000);
    let begun = thread_cpu_time();
    let words = split_words(&line).expect("every quote in the line closes");
    let cpu = thread_cpu_time().saturating_sub(begun);
    assert_eq!(words.len(), 300_000);
    assert_eq!(words[..5], ["npx", "-y", "a b", "c \" d", "e"]);
    assert!(cpu < MOST_CPU, "{cpu:?}");
    let begun = thread_cpu_time();
    assert!(split_words(&format!("run '{}", "x".repeat(2_000_000))).is_err(), "a single quote that does not close");
    assert!(split_words(&format!("run \"{}\\", "x ".repeat(1_000_000))).is_err(), "a double quote that does not close, with a backslash at its end");
    let cpu = thread_cpu_time().saturating_sub(begun);
    assert!(cpu < MOST_CPU, "{cpu:?}");
}

#[test]
fn a_nul_a_backslash_at_the_end_and_white_space_alone_are_words_or_none_and_never_a_panic() {
    assert_eq!(split_words("a\0b c\0").unwrap(), ["a\0b", "c\0"]);
    assert_eq!(split_words("a\\").unwrap(), ["a\\"], "a backslash is taken as it stands");
    assert!(split_words(&" \t\r\n ".repeat(100_000)).unwrap().is_empty());
    assert!(split_words("").unwrap().is_empty());
    assert_eq!(split_words("''").unwrap(), [""], "an empty quote is a word");
    assert_eq!(split_words("a\r\nb").unwrap(), ["a", "b"], "a line break is white space");
}
