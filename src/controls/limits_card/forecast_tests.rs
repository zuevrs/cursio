//! The line of the card that says a window will be used up before it resets (b3687): from how much is used and how much of the window's time is left, at the pace so far, the
//! window runs out in so long. It is told only where that is a clear overrun, never in the first tenth of a window, where a pace is only a guess, and it is a line, never a colour of
//! the bar. These tests count seconds and name the window; the words are `tr_f!`'s.

use super::*;

fn over(percent: u32, resets_in: &str) -> Part {
    Part { percent, fill: percent as f32 / 100.0, pace: Pace::Over, resets_in: resets_in.to_string(), at: "17:00".to_string() }
}

fn on(percent: u32, resets_in: &str) -> Part {
    Part { pace: Pace::On, ..over(percent, resets_in) }
}

fn said(five: Option<Part>, week: Option<Part>, month: Option<Part>) -> Said {
    Said { five, week, month, resets: None, old: None }
}

#[test]
fn a_window_that_would_be_used_up_well_before_its_reset_is_forecast_in_whole_minutes() {
    // Two hours of the five have passed (three are left) and 60% is used: the other 40% takes two thirds of the two hours, one hour and twenty minutes.
    assert_eq!(forecast(&said(Some(over(60, "3h")), None, None)), Some((Which::Five, 4_800)));
    // Half of a week has passed (3d 12h left) and 80% is used: the other 20% takes a quarter of the 3d 12h that have passed, 21 hours.
    assert_eq!(forecast(&said(None, Some(over(80, "3d 12h")), None)), Some((Which::Week, 75_600)));
    // A month: ten days gone, 20 left, 50% used: the other half takes another ten days.
    assert_eq!(forecast(&said(None, None, Some(over(50, "20d")))), Some((Which::Month, 864_000)));
}

#[test]
fn nothing_is_forecast_unless_the_overrun_is_clear() {
    // A window that is on its pace or under it says nothing: the pace is the card's own word, and a forecast comes only after it says over.
    assert_eq!(forecast(&said(Some(on(60, "3h")), None, None)), None);
    // The first tenth of a window is a guess, however fast it goes: ten minutes of the five hours are gone and 30% of them is used.
    assert_eq!(forecast(&said(Some(over(30, "4h 50m")), None, None)), None);
    // A window that is used up says so itself (`100% used`), and one that is due says it resets now.
    assert_eq!(forecast(&said(Some(over(100, "1h")), None, None)), None);
    assert_eq!(forecast(&said(Some(over(60, "now")), None, None)), None);
    // It runs out only a little before it resets: ten minutes left, 99% used, and the 1% is three minutes away. Little is lost, so nothing is said.
    assert_eq!(forecast(&said(Some(over(99, "10m")), None, None)), None);
    // Nothing used is no pace.
    assert_eq!(forecast(&said(Some(over(0, "3h")), None, None)), None);
    // And a window that was not told is not there.
    assert_eq!(forecast(&said(None, None, None)), None);
    // Ten minutes more left and the same overrun is clear: twenty minutes left, 97% used, and the rest is used in nine of them.
    assert_eq!(forecast(&said(Some(over(97, "20m")), None, None)), Some((Which::Five, 540)));
}

#[test]
fn of_two_windows_that_run_out_the_one_that_runs_out_first_is_named() {
    // The five hours run out in 80 minutes, the week in 21 hours: the five hours.
    assert_eq!(forecast(&said(Some(over(60, "3h")), Some(over(80, "3d 12h")), None)), Some((Which::Five, 4_800)));
    // Where the five hours are on their pace the week is what is named.
    assert_eq!(forecast(&said(Some(on(60, "3h")), Some(over(80, "3d 12h")), None)), Some((Which::Week, 75_600)));
    // And where the week is the one that runs out first (95 minutes, against two hours for the five hours), it is named before them.
    assert_eq!(forecast(&said(Some(over(50, "3h")), Some(over(99, "12h")), None)), Some((Which::Week, 5_700)));
}

#[test]
fn a_length_of_time_is_read_as_the_ladder_of_elapsed_writes_it() {
    for (span, seconds) in [("42s", 42), ("35m", 2100), ("1h", 3600), ("2h 10m", 7800), ("3d", 259_200), ("3d 4h", 273_600), ("", 0), ("soon", 0), ("now", 0), ("h", 0), ("5x", 0)] {
        assert_eq!(seconds_of(span), seconds, "{span:?}");
    }
    for secs in [1_i64, 59, 60, 3600, 7800, 90_000, 259_200, 273_600, 31 * 86_400] {
        let written = crate::elapsed::span_fine(secs);
        assert_eq!(seconds_of(&written), secs as u64, "{written} for {secs}");
    }
}
