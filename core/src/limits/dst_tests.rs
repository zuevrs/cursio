//! A reset that lies past a change to or from summer time is said on the clock of ITS day (b4927). `reset_clock` took one offset from UTC for the moment of the reading and for the moment of the
//! reset, so a weekly limit that resets after the night the clock goes forward (or back) was said an hour off. `reset_clock_by` asks for the offset at each of the two moments.

use super::*;

/// 2026-03-27 12:00 UTC, a Friday, and the night of 2026-03-29 at 01:00 UTC when Berlin goes from UTC+1 to UTC+2.
const FRIDAY_NOON: i64 = 1_774_612_800;
const BERLIN_FORWARD: i64 = 1_774_746_000;
/// 2026-03-30 09:00 UTC, the Monday after it.
const MONDAY_NINE: i64 = 1_774_861_200;

/// A zone that is `before` seconds ahead of UTC until `jump` and `after` seconds ahead from then on.
fn zone(before: i64, after: i64, jump: i64) -> impl Fn(i64) -> i64 {
    move |at| if at < jump { before } else { after }
}

#[test]
fn a_reset_after_the_clock_went_forward_is_said_on_the_summer_clock() {
    let berlin = zone(3600, 7200, BERLIN_FORWARD);
    assert_eq!(reset_clock_by(MONDAY_NINE, FRIDAY_NOON, &berlin), "Mon 11:00", "09:00 UTC is 11:00 in Berlin on that Monday");
    assert_eq!(reset_clock(MONDAY_NINE, FRIDAY_NOON, 3600), "Mon 10:00", "one offset for both moments said it an hour off: the fault");
    // Today's reset is today's clock: the offset of that day is the same for both moments.
    assert_eq!(reset_clock_by(FRIDAY_NOON + 3600, FRIDAY_NOON, &berlin), "14:00");
}

#[test]
fn a_reset_after_the_clock_went_back_is_said_on_the_winter_clock() {
    // 2026-10-23 12:00 UTC, a Friday; Berlin goes from UTC+2 to UTC+1 on 2026-10-25 at 01:00 UTC; the Monday at 09:00 UTC is 10:00 there.
    let berlin = zone(7200, 3600, 1_792_890_000);
    assert_eq!(reset_clock_by(1_793_005_200, 1_792_756_800, &berlin), "Mon 10:00");
}

#[test]
fn a_change_of_the_clock_can_move_the_day_of_the_reset_and_not_only_its_hour() {
    // Saturday 22:30 UTC is 23:30 in Berlin on that Saturday; the next night the clock goes forward, and Sunday 22:30 UTC is 00:30 of the Monday there.
    let berlin = zone(3600, 7200, BERLIN_FORWARD);
    let (saturday_late, sunday_late) = (1_774_737_000, 1_774_823_400);
    assert_eq!(reset_clock_by(sunday_late, saturday_late, &berlin), "Mon 00:30");
    assert_eq!(reset_clock(sunday_late, saturday_late, 3600), "Sun 23:30");
}

#[test]
fn a_zone_that_does_not_change_says_what_reset_clock_says() {
    for (at, now, offset) in [(MONDAY_NINE, FRIDAY_NOON, 3600), (FRIDAY_NOON + 7 * 3600, FRIDAY_NOON, -5 * 3600), (0, 0, 0), (86_400, 0, 0), (FRIDAY_NOON, FRIDAY_NOON, 19_800)] {
        assert_eq!(reset_clock_by(at, now, |_| offset), reset_clock(at, now, offset), "{at} {now} {offset}");
    }
}
