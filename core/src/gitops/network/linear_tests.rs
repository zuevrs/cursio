//! What `gh` printed on its error stream is outside text, and a line of requests that say no cause (`Get "http: Get "http: ...`) was looked through to its end from each of them for the `": ` that
//! ends a request: the square of the line, seconds for a quarter of a megabyte.

use super::*;
use crate::testkit::mutate::thread_cpu_time;
use std::time::Duration;

/// More than this of one thread's CPU time for a line of a few hundred kilobytes is a fault; read in linear time it takes a few milliseconds.
const MOST: Duration = Duration::from_millis(300);

#[test]
fn a_line_of_requests_that_say_no_cause_is_read_in_linear_time_and_is_no_fault_of_the_network() {
    for method in ["Get", "Post", "Put", "Patch", "Delete", "Head"] {
        let line = format!("{method} \"http: ").repeat(25_000);
        let begun = thread_cpu_time();
        let found = unreachable_of(&line);
        let cpu = thread_cpu_time().saturating_sub(begun);
        assert!(cpu < MOST, "{method}: {cpu:?} for {} bytes", line.len());
        assert_eq!(found, None, "{method}: no cause was said");
    }
}

#[test]
fn a_request_that_says_its_cause_is_a_fault_of_the_network_wherever_in_the_line_it_stands() {
    let said = |line: &str| unreachable_of(line);
    assert_eq!(said("Post \"https://api.github.com/graphql\": unexpected EOF"), Some(Unreachable::Network));
    assert_eq!(said("gh: Get \"https://x\": dial tcp 1.2.3.4:443: i/o timeout"), Some(Unreachable::Network));
    assert_eq!(said("could not create: Get \"https://x\": read: connection reset by peer"), Some(Unreachable::Network));
    assert_eq!(said(&format!("{}Get \"https://x\": context deadline exceeded", "Get \"http: ".repeat(1_000))), Some(Unreachable::Network), "the first that says its end decides");
    assert_eq!(said("Get \"http: Get \"http: no end here"), None);
}
