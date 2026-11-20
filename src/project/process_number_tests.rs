//! What `cursio project procs` is given as the number of a process is the number of one.

use super::*;

/// The number of a process is a whole number that a process can have: one that is larger is refused, and is not cut to the number that its low bits make (4294967297 is 1, the first process).
#[test]
fn a_number_of_a_process_that_does_not_fit_is_refused_and_not_cut_to_another() {
    for (option, number) in [("--from", u64::from(u32::MAX) + 2), ("--to", u64::from(u32::MAX) + 3)] {
        let said = run(&["procs".to_string(), option.to_string(), number.to_string()]).err().unwrap_or_default();
        assert!(said.contains(option) && said.contains("too large"), "{option} {number}: {said:?}");
    }
}
