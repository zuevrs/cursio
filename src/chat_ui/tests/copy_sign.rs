//! When a button that copied says so (`cards::says_copied`): for the row that was copied, from the moment of the copy and for as long as `COPIED`, and for no other row. The card of a failed turn
//! reads it for `Copy request ID` and `Copy details`, as the buttons of a message do. No size, colour, word or gap is pinned: what is read is which row and which moment.

use crate::chat_ui::cards::{COPIED, says_copied};
use std::time::{Duration, Instant};

#[test]
fn the_sign_is_up_for_the_row_that_was_copied_from_the_copy_until_its_time_is_up_and_not_after() {
    let then = Instant::now();
    let copied = Some((7, then));
    assert!(says_copied(copied, 7, then), "at the moment of the copy");
    assert!(says_copied(copied, 7, then + COPIED / 2), "half way");
    assert!(says_copied(copied, 7, then + COPIED - Duration::from_millis(1)), "a moment before its time is up");
    assert!(!says_copied(copied, 7, then + COPIED), "when its time is up it is down");
    assert!(!says_copied(copied, 7, then + COPIED * 3), "and it stays down");
}

#[test]
fn the_sign_is_up_for_no_other_row_and_for_no_copy_at_all() {
    let then = Instant::now();
    assert!(!says_copied(Some((7, then)), 8, then), "a copy of one row says nothing on another");
    assert!(!says_copied(Some((7, then)), 0, then), "not on the first row either");
    assert!(!says_copied(None, 7, then), "where nothing was copied there is nothing to say");
}

#[test]
fn a_clock_that_reads_earlier_than_the_copy_keeps_the_sign_up_and_does_not_fail() {
    // The motion clock of a test is pinned and may stand a little behind the moment that a copy was stamped with: the time since is then none at all, which is inside the sign's time.
    let now = Instant::now();
    assert!(says_copied(Some((3, now + Duration::from_secs(1))), 3, now));
}
