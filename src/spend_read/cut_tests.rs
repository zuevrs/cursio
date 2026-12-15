//! Whether the week and the month of the Subscriptions page say from which day they are whole: only where the cut of the record of the Threads falls inside the days that each tells of.

use super::*;

#[test]
fn a_week_and_a_month_say_from_which_day_they_are_whole_only_where_the_cut_falls_inside_their_days() {
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(20_000 * 86_400 + 12 * 3600);
    let offset = sessions::utc_offset(now);
    let today = (20_000 * 86_400 + 12 * 3600 + offset).div_euclid(86_400);
    // Nothing was cut: neither says anything.
    let (week, month) = spends_whole_from(&[], now, None);
    assert_eq!((week.from, month.from), (None, None));
    // Cut ten days back: the week is whole, the month is whole from the day after.
    let (week, month) = spends_whole_from(&[], now, Some(today - 10));
    assert_eq!((week.from, month.from), (None, Some(today - 10)));
    // Cut three days back: both say it.
    let (week, month) = spends_whole_from(&[], now, Some(today - 3));
    assert_eq!((week.from, month.from), (Some(today - 3), Some(today - 3)));
    // The first day that a window tells of is whole, so a cut that leaves it whole says nothing: seven days are today and six before it.
    let (week, month) = spends_whole_from(&[], now, Some(today - 6));
    assert_eq!((week.from, month.from), (None, Some(today - 6)));
    let (week, month) = spends_whole_from(&[], now, Some(today - 5));
    assert_eq!((week.from, month.from), (Some(today - 5), Some(today - 5)));
    // A day that has not come is today: nothing is whole before the last of the days.
    let (week, month) = spends_whole_from(&[], now, Some(today + 4));
    assert_eq!((week.from, month.from), (Some(today), Some(today)));
}
