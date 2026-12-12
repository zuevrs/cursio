//! The config file is looked at once a second and read when it changed. A file that an editor cuts to nothing and writes again is, for a
//! moment, empty and then half of itself: an empty file is a config of nothing but defaults, which would be put on the window (the
//! person's theme and font gone for a second, and a word that the file was taken up), and half of one has a mistake at a line that the
//! person has not written. So a file that was written a moment ago is not read yet: the look that comes when it has stood quiet (`CONFIG_QUIET`
//! after the one that found it busy, or at the next poll) finds it whole.

use super::{CONFIG_QUIET, is_changed_and_quiet, still_being_written};
use std::time::{Duration, SystemTime};

#[test]
fn a_file_written_a_moment_ago_may_still_be_being_written_and_one_that_stood_quiet_or_is_not_there_is_not() {
    let now = SystemTime::now();
    let written = |ago: Duration| Some((now - ago, 120));
    assert!(still_being_written(written(Duration::ZERO), now), "this very moment");
    assert!(still_being_written(written(CONFIG_QUIET - Duration::from_millis(1)), now), "just under the quiet time");
    assert!(!still_being_written(written(CONFIG_QUIET), now), "the quiet time has passed");
    assert!(!still_being_written(written(Duration::from_secs(30)), now));
    assert!(!still_being_written(None, now), "a file that is gone is not being written");
    // A time that has not come yet is not a write that is going on: a clock that was set back, or a file from another computer, is read.
    assert!(!still_being_written(Some((now + Duration::from_secs(60), 120)), now));
}

#[test]
fn the_quiet_time_is_shorter_than_a_look_so_a_file_is_taken_up_by_the_look_after_the_one_that_found_it_busy() {
    // The poll is once a second (`CONFIG_POLL`): a file that was busy at one look is looked at again `CONFIG_QUIET` later, and a file
    // that was written again meanwhile at the poll after it, so the wait that a person sees for a change they made is no more than
    // one poll (the same as before the quiet time was there), and the quiet time is far shorter than a poll.
    assert!(CONFIG_QUIET < super::CONFIG_POLL / 2, "{CONFIG_QUIET:?} is too long beside a look every {:?}", super::CONFIG_POLL);
}

#[test]
fn a_file_is_taken_up_when_it_changed_and_stood_quiet_and_not_before_or_for_what_was_seen() {
    let now = SystemTime::now();
    let (seen, changed) = (Some((now - Duration::from_secs(30), 120)), Some((now - Duration::from_secs(20), 130)));
    assert!(is_changed_and_quiet(seen, changed, now), "a file that changed and has stood quiet is taken up");
    assert!(!is_changed_and_quiet(seen, seen, now), "a file that is what was seen is not read again");
    assert!(!is_changed_and_quiet(seen, Some((now, 130)), now), "one that is being written is left for the look after it");
    assert!(is_changed_and_quiet(seen, None, now), "a file that is gone is a change: it is marked as seen, and nothing is read");
}
