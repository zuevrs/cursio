//! What the Used block keeps of when its figures were counted (`spent_after`): a read that fails does not make old figures new, and a read that was never made counts nothing.

use super::*;
use std::time::Duration;

fn spend_of(sessions: usize) -> sessions::Spend {
    let mut spend = sessions::Spend::default();
    spend.sessions = sessions;
    spend
}

fn known_at(then: Instant) -> Spent {
    Spent { week: spend_of(3), month: spend_of(9), at: then, counted: Some(then), trouble: None }
}

#[test]
fn a_read_that_comes_back_is_counted_at_the_time_of_the_read() {
    let now = Instant::now();
    let spent = spent_after(None, Ok((spend_of(2), spend_of(5))), now);
    assert_eq!((spent.week.sessions, spent.month.sessions), (2, 5));
    assert_eq!((spent.at, spent.counted, spent.trouble), (now, Some(now), None));
}

#[test]
fn a_read_that_fails_leaves_the_figures_that_were_known_with_the_time_they_were_read() {
    let then = Instant::now();
    let now = then + Duration::from_secs(300);
    let spent = spent_after(Some(&known_at(then)), Err("That computer is not reached".to_string()), now);
    assert_eq!((spent.week.sessions, spent.month.sessions), (3, 9), "what was known stays");
    assert_eq!(spent.counted, Some(then), "the figures are as old as they were: a failed read does not make them new");
    assert_eq!(spent.at, now, "the last try is noted, so the next read is a minute away");
}

#[test]
fn a_failed_first_read_counts_nothing() {
    let now = Instant::now();
    let spent = spent_after(None, Err("not reached".to_string()), now);
    assert_eq!((spent.week.sessions, spent.month.sessions, spent.counted, spent.trouble), (0, 0, None, None));
}

#[test]
fn a_cursio_that_is_older_over_there_is_said_and_nothing_is_counted() {
    let then = Instant::now();
    let now = then + Duration::from_secs(10);
    let spent = spent_after(Some(&known_at(then)), Err("Cursio on me@older is older than this one".to_string()), now);
    assert_eq!((spent.week.sessions, spent.counted), (0, None), "the figures of the computer that answered before are not the ones of this question");
    assert_eq!(spent.trouble.as_deref(), Some("Cursio on me@older is older than this one"));
}
