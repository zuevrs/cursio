//! The day of the copy that `plugin rollback` brings back (b1590): the moment is the name of a snapshot's folder (`newest_snapshot_ms`), so a folder
//! that is named with a number that no clock or calendar holds is a copy with no moment, never a panic in the sum and never a year of 584 million.

use super::*;

const NO_MOMENT: &str = "demo: rolled back to the copy that was kept before the last update";

#[test]
fn a_copy_whose_moment_no_calendar_holds_is_told_as_a_copy_with_no_moment() {
    for ms in [u64::MAX, u64::MAX - 1, i64::MAX as u64, (crate::asked::LAST_SECOND + 1) * 1000] {
        assert_eq!(rollback_line("demo", "folder", Some(ms)), NO_MOMENT, "{ms} ms");
        assert_eq!(rollback_line("demo", "", Some(ms)), NO_MOMENT, "{ms} ms, a record that named no revision");
    }
}

#[test]
fn a_revision_is_named_whatever_moment_the_copy_has() {
    assert_eq!(rollback_line("demo", "0123456789abcdef", Some(u64::MAX)), "demo: rolled back to 0123456");
}

#[test]
fn a_copy_whose_moment_a_calendar_holds_is_told_by_its_day() {
    let moment: u64 = 1_793_275_200_000;
    let day = crate::project::threads::day_of(std::time::UNIX_EPOCH + std::time::Duration::from_millis(moment));
    assert_eq!(rollback_line("demo", "folder", Some(moment)), format!("demo: rolled back to the copy of {day}"));
}
