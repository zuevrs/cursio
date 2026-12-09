//! A read of the limits that panics does not leave the feed reading for good (b4927). `poll` marks the feed as being read, reads, and marks it free again; a panic between the two left the mark, and
//! `due` never says yes while a read is under way, so the limits were never read again until the program was started afresh. The mark is taken back by a guard that runs when the read is left either way.
//! The feed here is the test's own: the program's (`FEED`) is shared by every test of the process.

use super::*;

fn empty_feed() -> Mutex<Feed> {
    Mutex::new(Feed { shown: Shown { claude: None, codex: None, antigravity: None, cursor: None, grok: None, omp: None }, last: None, reading: false })
}

#[test]
fn a_read_that_panics_leaves_the_feed_free_and_asked_again_after_the_usual_time() {
    let feed = empty_feed();
    let broke = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| poll_in(&feed, true, || panic!("a file of an agent could not be read"))));
    assert!(broke.is_err(), "the panic goes on: it is not hidden");
    let after = lock(&feed);
    assert!(!after.reading, "the feed said that a read was under way for good");
    assert!(after.last.is_some(), "it was asked once, and the next ask waits for the usual time");
    assert!(due(true, after.reading, after.last, Instant::now() + EVERY), "a later look is due again");
    assert!(!due(true, after.reading, after.last, Instant::now()), "and one at once is not");
}

#[test]
fn a_read_that_ends_well_is_kept_and_leaves_the_feed_free() {
    let feed = empty_feed();
    let found = poll_in(&feed, true, || Shown { claude: None, codex: None, antigravity: None, cursor: None, grok: None, omp: None });
    assert!(found.is_some(), "the feed was due: it was read");
    let after = lock(&feed);
    assert!(!after.reading);
    // A second look at once is not due, so it reads nothing.
    drop(after);
    assert!(poll_in(&feed, true, || panic!("not due: not read")).is_none());
}

#[test]
fn a_feed_of_a_window_that_is_not_in_front_is_not_read() {
    let feed = empty_feed();
    assert!(poll_in(&feed, false, || panic!("not in front: not read")).is_none());
    assert!(!lock(&feed).reading);
}
