//! Which window of a plan presses most and which period it is of (`Period`, `Said::pressing`, `Said::ranked`): one rule from a reading to the figure that a ring, a line or a chip says, and the
//! reset, the pace and the period that belong to that window travel with its figure. Every test has a clock of its own and reads no file and no feed.

use super::*;

const NOW: i64 = 1_790_000_000;
const TWO_HOURS: i64 = 2 * 3600;
const THREE_DAYS: i64 = 3 * 86_400;
const TWENTY_DAYS: i64 = 20 * 86_400;

/// What an agent told at `NOW`, each window as how much of it is used: the 5 hours reset in two hours, the week in three days and the month in twenty. None where the agent told none.
fn reading(five: Option<f32>, week: Option<f32>, month: Option<f32>) -> Limits {
    let window = |used: f32, resets_in: i64| Window { used, resets_at: NOW + resets_in };
    Limits {
        pools: Vec::new(),
        five_hour: five.map(|used| window(used, TWO_HOURS)),
        week: week.map(|used| window(used, THREE_DAYS)),
        month: month.map(|used| window(used, TWENTY_DAYS)),
        seen_at: NOW,
        plan: None,
    }
}

fn said_at(limits: &Limits, now: i64) -> Option<Said> {
    said(limits, now, 0)
}

/// Puts the bars back to saying what is used, whatever a test did to them (the switch is the thread's own in a test, but a test that stops half way should not leave it).
struct UsedAgain;

impl Drop for UsedAgain {
    fn drop(&mut self) {
        set_showing_left(false);
    }
}

#[test]
fn the_window_that_presses_is_the_one_with_the_greatest_figure_and_it_comes_with_its_period() {
    // (5 hours, week, month) as told, then the period that presses and how much of it is used.
    let cases: [((Option<f32>, Option<f32>, Option<f32>), Period, u32); 11] = [
        ((Some(78.0), Some(41.0), None), Period::Five, 78),
        ((Some(97.0), Some(12.0), None), Period::Five, 97),
        ((Some(20.0), Some(55.0), None), Period::Week, 55),
        ((None, Some(8.0), None), Period::Week, 8),
        ((None, None, Some(8.0)), Period::Month, 8),
        ((Some(3.0), None, Some(40.0)), Period::Month, 40),
        ((Some(10.0), Some(20.0), Some(30.0)), Period::Month, 30),
        ((Some(100.0), Some(99.0), None), Period::Five, 100),
        ((Some(0.0), Some(0.0), None), Period::Five, 0),
        ((None, Some(0.0), None), Period::Week, 0),
        ((Some(0.0), Some(1.0), Some(0.0)), Period::Week, 1),
    ];
    for ((five, week, month), period, percent) in cases {
        let said = said_at(&reading(five, week, month), NOW).expect("a window that has not reset");
        let pressing = said.pressing().expect("a window is told");
        assert_eq!((pressing.period, pressing.part.percent), (period, percent), "{five:?} {week:?} {month:?}");
        assert_eq!(said.part(pressing.period), Some(pressing.part), "the figure is the one of its own period: {five:?} {week:?} {month:?}");
        assert_eq!(tightest(&said).map(|part| part.percent), Some(percent), "the chip says what the line says: {five:?} {week:?} {month:?}");
    }
}

#[test]
fn windows_that_say_the_same_figure_go_by_the_order_of_the_card_and_by_the_figure_that_the_card_says() {
    let presses = |five: Option<f32>, week: Option<f32>, month: Option<f32>| {
        said_at(&reading(five, week, month), NOW).and_then(|said| said.pressing().map(|share| share.period))
    };
    assert_eq!(presses(Some(50.0), Some(50.0), Some(50.0)), Some(Period::Five));
    assert_eq!(presses(None, Some(50.0), Some(50.0)), Some(Period::Week));
    assert_eq!(presses(Some(50.0), Some(50.4), None), Some(Period::Five), "50.4 is 50 on the card: the two say the same");
    assert_eq!(presses(Some(49.9), Some(50.0), None), Some(Period::Week), "49.9 is 49 on the card: the week is the nearer");
    assert_eq!(presses(Some(50.9), Some(50.0), None), Some(Period::Five));
    assert_eq!(presses(Some(0.0), Some(0.0), Some(0.0)), Some(Period::Five), "nothing used anywhere: the 5 hours, which the card lists first");
}

#[test]
fn the_windows_are_ranked_by_what_is_used_and_the_one_that_presses_is_the_first_of_them() {
    let said = said_at(&reading(Some(30.0), Some(85.0), Some(30.0)), NOW).unwrap();
    let ranked: Vec<(Period, u32)> = said.ranked().iter().map(|share| (share.period, share.part.percent)).collect();
    assert_eq!(ranked, vec![(Period::Week, 85), (Period::Five, 30), (Period::Month, 30)], "the two that say 30 keep the order of the card");
    let card: Vec<Period> = said.shares().iter().map(|share| share.period).collect();
    assert_eq!(card, Period::ALL.to_vec(), "the card lists them in its own order, whatever the figures");
    assert_eq!(said.pressing(), said.ranked().first().copied());
}

#[test]
fn a_figure_keeps_the_reset_the_pace_and_the_bar_of_its_own_window() {
    // Three windows that differ in every way: the figure of one is never read with the reset or the pace of another. The 5 hours and the week are well under what their time says, the month is on it.
    let limits = reading(Some(10.0), Some(22.5), Some(30.0));
    let said = said_at(&limits, NOW).unwrap();
    let pressing = said.pressing().unwrap();
    let month = limits.month.unwrap();
    assert_eq!(pressing.period, Period::Month);
    assert_eq!(pressing.part.percent, 30);
    assert_eq!(pressing.part.fill, month.used / 100.0);
    assert_eq!(pressing.part.resets_in, reset_in(month, NOW));
    assert_eq!(pressing.part.at, reset_clock(month.resets_at, NOW, 0));
    assert_eq!(pressing.part.pace, Pace::On, "counted against the month's own length, a third of it gone with 30 used");
    let five = said.five.as_ref().unwrap();
    assert_eq!(five.pace, Pace::Under, "the 5 hours are another window with another pace");
    assert_ne!(five.resets_in, pressing.part.resets_in);
    // `resets` is the next reset on the clock, which is the 5 hours' and is not the reset of the window that presses: whoever says a figure takes the reset from its window.
    assert_eq!(said.resets.as_deref(), Some(five.at.as_str()));
    assert_ne!(said.resets.as_deref(), Some(pressing.part.at.as_str()));
}

#[test]
fn what_the_bars_say_used_or_left_does_not_move_which_window_presses() {
    let _back = UsedAgain;
    set_showing_left(false);
    let said = said_at(&reading(Some(30.0), Some(85.0), None), NOW).unwrap();
    let described = |said: &Said| said.pressing().map(|share| (share.period, share.part.percent, share.part.shown_percent()));
    assert_eq!(described(&said), Some((Period::Week, 85, 85)));
    set_showing_left(true);
    assert_eq!(described(&said), Some((Period::Week, 85, 15)), "the same window; only the figure that the bar says is turned");
    assert_eq!(tightest(&said).map(|part| part.percent), Some(85));
    assert_eq!(said.ranked().first().map(|share| share.period), Some(Period::Week));
}

#[test]
fn over_every_mix_of_windows_the_choice_is_the_greatest_whole_percent_and_the_earliest_period_of_those_that_tie() {
    let figures = [None, Some(0.0), Some(0.9), Some(1.0), Some(49.9), Some(50.0), Some(99.9), Some(100.0)];
    for five in figures {
        for week in figures {
            for month in figures {
                let limits = reading(five, week, month);
                let told = [(Period::Five, five), (Period::Week, week), (Period::Month, month)];
                // The oracle: a plain walk over the windows in the order of the card, the greater whole percent taking the place and a tie leaving it.
                let mut expected: Option<(Period, u32)> = None;
                for (period, used) in told {
                    if let Some(used) = used {
                        let percent = used.floor() as u32;
                        if expected.is_none_or(|(_, held)| percent > held) {
                            expected = Some((period, percent));
                        }
                    }
                }
                let Some(said) = said_at(&limits, NOW) else {
                    assert_eq!(expected, None, "no window told, nothing presses: {limits:?}");
                    continue;
                };
                assert_eq!(said.pressing().map(|share| (share.period, share.part.percent)), expected, "{limits:?}");
                assert_eq!(tightest(&said).map(|part| part.percent), expected.map(|(_, percent)| percent), "{limits:?}");
                let ranked = said.ranked();
                assert_eq!(ranked.len(), told.iter().filter(|(_, used)| used.is_some()).count(), "every window told is ranked once: {limits:?}");
                for pair in ranked.windows(2) {
                    let (above, below) = (pair[0], pair[1]);
                    assert!(
                        above.part.percent > below.part.percent || (above.part.percent == below.part.percent && above.period < below.period),
                        "{above:?} stands before {below:?}: {limits:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn the_window_that_presses_moves_to_the_next_when_it_resets_and_never_to_a_zero_that_was_made_up() {
    // The 5 hours are the nearer to the limit and reset in an hour; the week is behind.
    let limits = Limits {
        pools: Vec::new(),
        five_hour: Some(Window { used: 92.0, resets_at: NOW + 3600 }),
        week: Some(Window { used: 40.0, resets_at: NOW + THREE_DAYS }),
        month: None,
        seen_at: NOW,
        plan: None,
    };
    let pressing_at = |now: i64| said_at(&limits, now).and_then(|said| said.pressing().map(|share| (share.period, share.part.percent)));
    assert_eq!(pressing_at(NOW), Some((Period::Five, 92)));
    assert_eq!(pressing_at(NOW + 3599), Some((Period::Five, 92)), "a second before the reset the 5 hours are still the window");
    assert_eq!(pressing_at(NOW + 3600), Some((Period::Week, 40)), "at the reset they are over, and it is the week that presses, not a 0% of a window that nothing is known of");
    let after = said_at(&limits, NOW + 3600).unwrap();
    assert!(after.part(Period::Five).is_none());
    assert_eq!(after.shares().len(), 1);
    assert_eq!(pressing_at(NOW + THREE_DAYS), None, "and with the week over too nothing is said at all");
}

#[test]
fn a_plan_that_tells_the_week_alone_has_no_five_hours_and_no_month() {
    let said = said_at(&reading(None, Some(8.0), None), NOW).unwrap();
    assert!(said.five.is_none() && said.month.is_none(), "no window is made up beside the one that was told");
    let shares = said.shares();
    assert_eq!(shares.len(), 1);
    assert_eq!((shares[0].period, shares[0].part.percent), (Period::Week, 8));
    assert_eq!(said.brief(), "week 8%");
}

#[test]
fn the_periods_are_the_three_windows_in_the_order_of_the_card_and_each_knows_its_length() {
    assert_eq!(Period::ALL, [Period::Five, Period::Week, Period::Month]);
    assert_eq!(Period::ALL.map(Period::span), [FIVE_HOURS, WEEK, MONTH]);
    assert!(Period::Five < Period::Week && Period::Week < Period::Month, "a tie goes to the earlier");
    // The line of a limit that is near names its windows by the same type: there is one list of the periods.
    let span: near::Span = Period::Week;
    assert_eq!(span, Period::Week);
    // A reading finds its window by the period.
    let told = reading(Some(1.0), Some(2.0), Some(3.0));
    assert_eq!(Period::ALL.map(|period| told.window(period).map(|window| window.used)), [Some(1.0), Some(2.0), Some(3.0)]);
    assert_eq!(Limits::default().window(Period::Week), None);
}

#[test]
fn a_window_with_no_length_is_put_in_a_period_by_how_far_off_its_reset_is() {
    assert_eq!(Period::by_reach(-5), Period::Five, "a reset that is past is no further than the window is long");
    assert_eq!(Period::by_reach(3600), Period::Five);
    assert_eq!(Period::by_reach(FIVE_HOURS + 600), Period::Five, "a window that was just renewed says up to ten minutes more than its length");
    assert_eq!(Period::by_reach(FIVE_HOURS + 601), Period::Week);
    assert_eq!(Period::by_reach(3 * 86_400), Period::Week);
    assert_eq!(Period::by_reach(WEEK + 86_400), Period::Week, "and a week says up to a day more");
    assert_eq!(Period::by_reach(WEEK + 86_401), Period::Month);
    assert_eq!(Period::by_reach(MONTH), Period::Month);
}
