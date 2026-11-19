//! The dates that git prints for a commit and for a branch, put through the rows of `@git:`: a date is the digits that the commit holds, so a repository made by a
//! tool that wrote milliseconds, or by hand, has dates that no clock holds. The row of such a commit is a row like any other.

use super::*;
use std::time::{Duration, UNIX_EPOCH};

/// What `git log` said for one commit, in the format that `gitops::log` asks for, with `date` as the digits of its date.
fn one_commit_dated(date: &str) -> Vec<gitops::Commit> {
    gitops::parse_log(&format!("a1b2c3d4e5f60718293a4b5c6d7e8f9012345678\x1fa1b2c3d\x1fAda\x1f{date}\x1fFix the loader\x1e\n"))
}

#[test]
fn a_commit_dated_beyond_what_a_clock_holds_is_a_row_with_the_date_of_a_commit_that_is_ahead_and_never_a_panic() {
    let now = UNIX_EPOCH + Duration::from_secs(1_800_000_000);
    // A Windows clock ends in the year 30828 (about 9.2e11 seconds after 1970), where a Unix one holds every number that a commit can say; and `UNIX_EPOCH` plus a
    // `Duration` that the clock cannot hold is a panic. A date of the year 5138 is one that both hold.
    for date in ["99999999999", "1000000000000", "1800000000000", "253402300800", "9223372036854775807"] {
        let rows = git_refs_of(&one_commit_dated(date), &[], now);
        assert_eq!(rows.len(), 1, "{date}");
        assert_eq!(rows[0].about, "Ada \u{b7} just now", "a commit that is dated ahead of the clock is just now, as it is where the clock holds the date: {date}");
    }
}
