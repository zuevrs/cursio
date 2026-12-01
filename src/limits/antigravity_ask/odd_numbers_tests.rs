//! The numbers of a sentence of the report that are not the ones a person writes: a length that does not add up in 64 bits, one that no calendar holds, and one with a fraction. A sentence is read
//! exactly or not at all: none of them may stop the thread that asked (the card says "asking" until that thread settles), and none may be read as a number that was not written.

use super::*;

const NOW: i64 = 1_790_000_000;

#[test]
fn a_length_of_time_that_does_not_add_up_or_that_no_calendar_holds_is_no_reset() {
    // Each part fits in a number with its unit, and their sum does not.
    assert_eq!(reset_in("45% used, resets in 9000000000000000000s 9000000000000000000s"), None);
    assert_eq!(reset_in("45% used, resets in 9000000000000000000 s and 9000000000000000000 s"), None);
    // One part that fits, and is more seconds than the last year of a calendar has.
    assert_eq!(reset_in("45% used, resets in 9223372036854775000 s"), None);
    assert_eq!(read_report("Pro  45% used, resets in 9223372036854775000 s", NOW), None, "no window is made of a reset that no clock can say");
    assert!(quotas_in("Pro  45% used, resets in 9223372036854775000 s", NOW).is_empty(), "the line is no quota at all");
    // A long length that a calendar holds is still read.
    assert_eq!(reset_in("45% used, resets in 3650 days"), Some(3650 * 86_400));
}

#[test]
fn a_length_with_a_fraction_is_no_length_and_is_never_read_as_another_number() {
    for line in ["45% used, resets in 1.5 hours", "45% used, resets in 1,5 hours", "45% used, resets in 2.5h", "45% used, resets in 2.5 h 10 m"] {
        assert_eq!(reset_in(line), None, "{line}");
        assert_eq!(quota_of(line).map(|quota| quota.resets_in), None, "{line}");
    }
    // What is written as whole numbers is read as it was.
    assert_eq!(reset_in("45% used, resets in 1 hour 30 minutes"), Some(5400));
    assert_eq!(reset_in("45% used, resets in 2h 30m"), Some(9000));
}
