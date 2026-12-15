//! The time that the file of the models' lists says a list was seen at (`agent_models_seen.json`, seconds since 1970). It is a number of a file that Cursio wrote a run ago, or that a person
//! edited, or that a disk damaged, and `UNIX_EPOCH` plus `Duration::from_secs(u64::MAX)` panics on every system, as does a number past the year 30828 on Windows, whose clock ends there: the
//! menu of the models and the read that asks again for a week-old list both ask how long ago the list was seen, so one such number took the window down every time the menu was opened. A
//! number that no clock holds is 1970 itself, as it is where a Sessions line reads one (`asked::time_of`): the list is then a very old one, and it is asked again.
//!
//! They run in the window's build (the module is not in the one without a window), so that they are run on a Mac.

use super::*;

fn listing(values: &[&str]) -> Vec<(String, String)> {
    values.iter().map(|value| (value.to_string(), value.to_uppercase())).collect()
}

#[test]
fn a_list_that_the_file_says_was_seen_at_a_time_that_no_clock_holds_is_a_very_old_list_and_not_a_panic() {
    let dir = crate::testkit::scratch::dir("small-jobs-far-time");
    let _disk = keep_in(&dir);
    let numbers = [
        ("the largest number", u64::MAX),
        ("half of it", u64::MAX / 2),
        ("a billion years on", 1 << 55),
        // Past the year 30828, where the clock of Windows ends: `UNIX_EPOCH` plus these panics there only.
        ("past the clock of Windows", 1_000_000_000_000),
        ("a second past the year 9999", crate::asked::LAST_SECOND + 1),
    ];
    for (n, (what, at)) in numbers.into_iter().enumerate() {
        // One agent key for each number: a list that is the same as the file's is not written again, and its time would stay.
        let agent = format!("small-jobs-far-time-{n}");
        keep_for_test(&agent, &listing(&["a"]), at);
        assert_eq!(kept_on_disk(&agent).map(|(_, at)| at), Some(at), "{what}: the fixture is in the file as it was written");
        *held(&DISK) = None;
        let now = SystemTime::now();
        let age = age_of(&agent, now).unwrap_or_else(|| panic!("{what}: a list of an earlier run has an age"));
        assert!(age > Duration::from_secs(7 * 86_400), "{what}: a time that no clock holds is a list that is old, so that the tab asks again (`models_probe::STALE_AFTER`): {age:?}");
        assert!(kept_ago(&agent, now).is_some(), "{what}: and the menu says how long ago, whatever it says");
    }
}

#[test]
fn a_time_in_the_future_that_a_clock_could_hold_is_an_old_list_and_is_still_no_panic() {
    let dir = crate::testkit::scratch::dir("small-jobs-future-time");
    let _disk = keep_in(&dir);
    let now = SystemTime::now();
    let ahead = now.duration_since(UNIX_EPOCH).unwrap().as_secs() + 3 * 86_400;
    keep_for_test("small-jobs-future-time", &listing(&["a"]), ahead);
    *held(&DISK) = None;
    // This pinned `Duration::ZERO` ("seen just now"), under which the list stood as new for ever and was never asked again; a time that is ahead of the clock is a list of a week now (`age_since`).
    assert_eq!(age_of("small-jobs-future-time", now), Some(crate::models_probe::STALE_AFTER), "a list that was seen three days from now has no age to go by: it is asked again");
    assert!(kept_ago("small-jobs-future-time", now).is_some());
}
