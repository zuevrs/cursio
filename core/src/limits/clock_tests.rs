//! How old a reading is and where its windows stand are the clock's to say, and the clock is the test's: every test names the time it asks at, a reading told a long way before or after it, and what
//! it says of the window that presses. Nothing reads the time of the machine and nothing waits.

use super::*;

const NOW: i64 = 1_790_000_000;
const THREE_DAYS: i64 = 3 * 86_400;

fn window(used: f32, resets_in: i64) -> Option<Window> {
    Some(Window { used, resets_at: NOW + resets_in })
}

/// A reading that was told at `seen_at`: the 5 hours reset in one hour, the week in three days.
fn told(five: f32, week: f32, seen_at: i64) -> Limits {
    Limits { pools: Vec::new(), five_hour: window(five, 3600), week: window(week, THREE_DAYS), month: None, seen_at, plan: None }
}

#[test]
fn a_reading_is_old_after_ten_minutes_and_never_by_a_clock_that_is_behind_or_a_time_that_is_not_known() {
    let old = |seen_at: i64| said(&told(10.0, 20.0, seen_at), NOW, 0).map(|card| card.old.is_some());
    assert_eq!(old(NOW), Some(false));
    assert_eq!(old(NOW - STALE), Some(false), "ten minutes to the second is not yet old");
    assert_eq!(old(NOW - STALE - 1), Some(true));
    assert_eq!(old(NOW + 1), Some(false), "told a second from now: a clock that is a little behind");
    assert_eq!(old(NOW + 3 * 3600), Some(false), "and one that is a long way behind");
    assert_eq!(old(0), Some(false), "a reading that was not dated is not said to be old: nothing is known of its age");
    // The age that is said is never a time before it was told.
    let ahead = said(&told(10.0, 20.0, NOW + 600), NOW, 0).unwrap();
    assert_eq!(ahead.age(), None);
}

#[test]
fn how_old_a_reading_is_is_said_beside_the_window_that_presses_and_never_changes_which_one_it_is() {
    // The 5 hours at 92%, which reset in an hour, and the week at 20%.
    for seen_ago in [0, 60, STALE, STALE + 1, 3000] {
        let card = said(&told(92.0, 20.0, NOW - seen_ago), NOW, 0).expect("the 5 hours have not reset");
        assert_eq!(card.pressing().map(|share| (share.period, share.part.percent)), Some((Period::Five, 92)), "{seen_ago}");
        assert_eq!(card.old.is_some(), seen_ago > STALE, "{seen_ago}");
        let left = left_words(&card).expect("a window was told");
        assert!(left.starts_with("8% left"), "{left}");
        assert_eq!(left.contains("as of"), seen_ago > STALE, "{left}");
    }
}

#[test]
fn a_clock_that_is_far_behind_or_far_ahead_says_the_same_figures_for_what_has_not_reset_and_nothing_for_what_has() {
    let reading = told(30.0, 60.0, NOW);
    let at = |now: i64| said(&reading, now, 0).map(|card| card.shares().iter().map(|share| (share.period, share.part.percent)).collect::<Vec<_>>());
    let both = vec![(Period::Five, 30), (Period::Week, 60)];
    assert_eq!(at(NOW), Some(both.clone()));
    assert_eq!(at(NOW - 86_400), Some(both.clone()), "a clock a day behind: the same windows, and the same figures");
    assert_eq!(at(NOW + 3599), Some(both), "a second before the 5 hours reset");
    assert_eq!(at(NOW + 3600), Some(vec![(Period::Week, 60)]), "at the second that they reset they are over, and the week is not");
    assert_eq!(at(NOW + THREE_DAYS), None, "every window is over: nothing is said, and no zero in its place");
}

#[test]
fn a_clock_that_steps_back_after_a_reset_has_the_window_again_with_the_figure_it_had() {
    // The window is a fact of the reading and the clock only says whether it counts: what was over is back when the clock says it is not, and it is not made into a zero or dropped for good.
    let reading = told(92.0, 20.0, NOW);
    let press = |now: i64| said(&reading, now, 0).and_then(|card| card.pressing().map(|share| (share.period, share.part.percent)));
    assert_eq!(press(NOW + 3599), Some((Period::Five, 92)));
    assert_eq!(press(NOW + 3601), Some((Period::Week, 20)), "the 5 hours are over");
    assert_eq!(press(NOW + 3599), Some((Period::Five, 92)), "the clock was set back");
}

#[test]
fn the_pace_of_a_window_is_told_from_the_clock_and_never_moves_the_window_that_presses() {
    // A window that is early in its time and has used much is over the pace, one that has used little late in it is under, and neither says which window presses.
    let early = Limits { pools: Vec::new(), five_hour: window(60.0, FIVE_HOURS - 60), week: window(70.0, 6 * 86_400), month: None, seen_at: NOW, plan: None };
    let card = said(&early, NOW, 0).unwrap();
    assert_eq!(card.five.as_ref().map(|part| part.pace), Some(Pace::Over));
    assert_eq!(card.pressing().map(|share| (share.period, share.part.percent)), Some((Period::Week, 70)));
    let later = said(&early, NOW + 4 * 3600, 0).unwrap();
    assert_eq!(later.five.as_ref().map(|part| part.pace), Some(Pace::Under), "four hours on, 60% used is under what an even use would have");
    assert_eq!(later.pressing().map(|share| (share.period, share.part.percent)), Some((Period::Week, 70)));
}
