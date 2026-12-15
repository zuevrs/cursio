//! A git catalog is kept in a folder with a stamp of the second that it was fetched, and it is fetched again when the stamp is old. A stamp is a time
//! that a file holds: the clock may have been put back since it was written.

use super::*;

#[test]
fn a_catalog_is_young_for_an_hour_after_its_stamp_and_a_stamp_ahead_of_the_clock_is_not_a_young_one() {
    const NOW: u64 = 1_700_000_000;
    let hour = CATALOG_TTL_SECS;
    for (fetched, young, what) in [
        (NOW, true, "fetched just now"),
        (NOW - 1, true, "a second ago"),
        (NOW - (hour - 1), true, "a second short of the hour"),
        (NOW - hour, false, "an hour ago"),
        (NOW - 10 * hour, false, "long ago"),
        (0, false, "no stamp, or one that does not read"),
        (NOW + 1, false, "a second ahead of the clock"),
        (NOW + 365 * 86_400, false, "a year ahead: the clock was ahead when it was written"),
        (u64::MAX, false, "a stamp that no clock reaches"),
    ] {
        assert_eq!(catalog_is_young(fetched, NOW), young, "{what}");
    }
}
