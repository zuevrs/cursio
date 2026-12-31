//! The pace line of a window's block: when a window that is used faster than its time passes is full, at the pace it has had. `full_in` is tried on its own, over the edges where it says
//! nothing and the edges between a minute, an hour and a day; then the card is asked where it holds the line (a window marked as going faster than its time, whose numbers say when it is
//! full, and no other) and what the height that a menu is told counts for it. These tests count units and name windows; the English words are `tr_n!`'s and `tr_f!`'s, and a test of the Russian
//! ones looks only at their forms.

use super::pace::{FullIn, full_in};
use super::*;
use crate::i18n::Lang;

const FIVE: i64 = crate::limits::FIVE_HOURS;
const WEEK: i64 = crate::limits::WEEK;
const MONTH: i64 = crate::limits::MONTH;

fn over(percent: u32, resets_in: &str) -> Part {
    Part { percent, fill: percent as f32 / 100.0, pace: Pace::Over, resets_in: resets_in.to_string(), at: "17:00".to_string() }
}

fn on(percent: u32, resets_in: &str) -> Part {
    Part { pace: Pace::On, ..over(percent, resets_in) }
}

fn said(five: Option<Part>, week: Option<Part>, month: Option<Part>) -> Said {
    Said { pools: Vec::new(), five, week, month, resets: None, old: None }
}

/// Two heights are the same where they differ by less than a hundredth of a point (a sum of floats is not always the number that it adds up to).
fn same(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.01
}

#[test]
fn a_window_is_full_in_the_whole_minutes_hours_or_days_that_its_pace_leaves() {
    // Every share below is a sum of halves, quarters and eighths, which a float holds exactly, so the time that comes out is the time that the sum says. The pace is the used share over the
    // share of the time passed, and what is left to use takes as long as that ratio makes it.
    let table: [(&str, f32, f32, i64, FullIn); 15] = [
        ("five hours, half gone, three quarters used: 50 minutes", 0.75, 0.5, FIVE, FullIn::Minutes(50)),
        ("a week, a quarter gone, three quarters used: 14 hours", 0.75, 0.25, WEEK, FullIn::Hours(14)),
        ("a week, half gone, three quarters used: 28 hours is one day", 0.75, 0.5, WEEK, FullIn::Days(1)),
        ("a month, a quarter gone, half used: seven days and a half is seven", 0.5, 0.25, MONTH, FullIn::Days(7)),
        ("a month, an eighth gone, half used: three days and three quarters is three, never four", 0.5, 0.125, MONTH, FullIn::Days(3)),
        ("a week, an eighth gone, three sixteenths used, a step past the margin: 91 hours is three days", 0.1875, 0.125, WEEK, FullIn::Days(3)),
        ("five hours, an eighth gone, three quarters used: 12 minutes", 0.75, 0.125, FIVE, FullIn::Minutes(12)),
        ("a week, half gone, five eighths used: 50 hours and 24 minutes is two days", 0.625, 0.5, WEEK, FullIn::Days(2)),
        // Shares that a float does not hold: the sums are 80 minutes and 21 hours, and a sum that comes out even is not taken a unit short.
        ("five hours, two fifths gone, three fifths used: 80 minutes is one hour", 0.6, 0.4, FIVE, FullIn::Hours(1)),
        ("a week, half gone, four fifths used: 21 hours", 0.8, 0.5, WEEK, FullIn::Hours(21)),
        // The edges between the units, on a window of four hours (and of four days) that has a quarter gone, where half is used: the time to full is the time that has passed.
        ("59 minutes and 59 seconds", 0.5, 0.25, 14_396, FullIn::Minutes(59)),
        ("exactly an hour", 0.5, 0.25, 14_400, FullIn::Hours(1)),
        ("23 hours and 59 minutes", 0.5, 0.25, 4 * 86_399, FullIn::Hours(23)),
        ("exactly a day", 0.5, 0.25, 4 * 86_400, FullIn::Days(1)),
        // A minute at the least: under one it is a minute, and 119 seconds are one minute, cut and not rounded up.
        ("59 seconds is a minute", 0.5, 0.25, 4 * 59, FullIn::Minutes(1)),
    ];
    for (what, used, elapsed, span, expected) in table {
        assert_eq!(full_in(used, elapsed, span), Some(expected), "{what}");
    }
    assert_eq!(full_in(0.5, 0.25, 4 * 119), Some(FullIn::Minutes(1)), "119 seconds: one minute, cut");
    assert_eq!(full_in(0.5, 0.25, 4 * 7_199), Some(FullIn::Hours(1)), "7199 seconds: one hour, cut");
}

#[test]
fn nothing_is_said_where_the_pace_is_not_faster_than_the_time_or_is_only_a_guess() {
    let says = |used: f32, elapsed: f32, span: i64| full_in(used, elapsed, span);
    // Not faster than the time: on it, or under it.
    assert_eq!(says(0.5, 0.5, WEEK), None, "on its pace");
    assert_eq!(says(0.25, 0.5, WEEK), None, "under it");
    // Faster than the time by less than the margin of the plan's own dot (5 points of a hundred): 17 points used where an eighth is gone.
    assert_eq!(says(0.171_875, 0.125, WEEK), None, "ahead of its time by less than the margin");
    assert!(says(0.1875, 0.125, WEEK).is_some(), "and a step past the margin it is said");
    assert_eq!(says(0.796_875, 0.75, WEEK), None, "the margin is the same near the end of a window");
    assert!(says(0.8125, 0.75, WEEK).is_some());
    // Ahead of its time, but not by enough to be sure: it would last more than three quarters of the time that is left.
    assert_eq!(says(0.5625, 0.5, WEEK), None, "a little over its pace is no clear overrun");
    // The first tenth of a window is a guess, however fast it goes.
    assert_eq!(says(0.75, 0.093_75, FIVE), None, "less than a tenth has passed");
    assert!(says(0.75, 0.125, FIVE).is_some(), "an eighth has");
    // Nothing used yet is no pace, and a window that is full has nothing ahead of it.
    for used in [0.0, -0.5, 1.0, 1.5] {
        assert_eq!(says(used, 0.5, WEEK), None, "used {used}");
    }
    // A reset that is missing or past is a window at its end or beyond it, and a time before it began is no time.
    for elapsed in [1.0, 1.5, -0.5, 0.0] {
        assert_eq!(says(0.75, elapsed, WEEK), None, "elapsed {elapsed}");
    }
    // A window that has no length, and numbers that are no numbers.
    assert_eq!(says(0.75, 0.5, 0), None);
    assert_eq!(says(0.75, 0.5, -WEEK), None);
    assert_eq!(says(f32::NAN, 0.5, WEEK), None);
    assert_eq!(says(0.75, f32::NAN, WEEK), None);
    assert_eq!(says(f32::INFINITY, 0.5, WEEK), None);
    assert_eq!(says(0.75, f32::INFINITY, WEEK), None);
}

#[test]
fn the_line_says_its_count_and_a_count_of_one_is_the_singular_in_each_unit() {
    let _speaking = crate::testkit::i18n::forced::speak(Lang::En);
    let units: [fn(u64) -> FullIn; 3] = [FullIn::Minutes, FullIn::Hours, FullIn::Days];
    for unit in units {
        // The line with its count taken out is the form that the count asked for.
        let form = |n: u64| super::pace::words(unit(n)).replace(&n.to_string(), "#");
        for n in [1_u64, 2, 5, 11, 21, 40] {
            assert!(super::pace::words(unit(n)).contains(&n.to_string()), "the line says {n}");
        }
        assert_ne!(form(1), form(2), "one is not said as two are");
        assert_eq!(form(2), form(5));
        assert_eq!(form(11), form(21), "English has only one and many");
    }
}

#[test]
fn the_line_has_the_three_forms_of_a_count_in_russian_in_each_unit_and_no_english_left() {
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    let units: [fn(u64) -> FullIn; 3] = [FullIn::Minutes, FullIn::Hours, FullIn::Days];
    for unit in units {
        let form = |n: u64| super::pace::words(unit(n)).replace(&n.to_string(), "#");
        let (one, few, many) = (form(1), form(2), form(5));
        assert!(one != few && few != many && one != many, "three forms of one count: {one} / {few} / {many}");
        for (n, like) in [(21, &one), (31, &one), (22, &few), (24, &few), (25, &many), (11, &many), (12, &many), (14, &many), (20, &many), (111, &many)] {
            assert_eq!(&form(n), like, "{n}");
        }
        for line in [&one, &few, &many] {
            assert!(!line.chars().any(|c| c.is_ascii_alphabetic()), "a row of the table has every word of {line}");
        }
    }
}

#[test]
fn a_window_has_a_pace_line_where_the_pace_says_when_it_is_full_and_nowhere_else() {
    // Half of a week has passed (3d 12h are left) and 80% is used: the other 20% takes a quarter of what has passed, 21 hours.
    assert_eq!(full_in_of(Period::Week, &over(80, "3d 12h")), Some(FullIn::Hours(21)));
    // Two hours of the five have passed (three are left) and 60% is used: the other 40% takes two thirds of the two hours, one hour and twenty minutes.
    assert_eq!(full_in_of(Period::Five, &over(60, "3h")), Some(FullIn::Hours(1)));
    // A month, ten days gone, 20 left, half used: another ten days.
    assert_eq!(full_in_of(Period::Month, &over(50, "20d")), Some(FullIn::Days(10)));
    // The same numbers in a window that the card does not mark as going faster than its time say nothing: the line follows the dot beside the figure, and never says what the dot does not.
    assert_eq!(full_in_of(Period::Week, &on(80, "3d 12h")), None);
    assert_eq!(full_in_of(Period::Week, &Part { pace: Pace::Under, ..over(80, "3d 12h") }), None);
    // Marked as going faster, but the window's numbers do not say when: the first tenth of the five hours, a window that is used up, one that is not used, and one that resets now.
    assert_eq!(full_in_of(Period::Five, &over(30, "4h 50m")), None);
    assert_eq!(full_in_of(Period::Five, &over(100, "1h")), None);
    assert_eq!(full_in_of(Period::Five, &over(0, "3h")), None);
    assert_eq!(full_in_of(Period::Five, &over(60, "now")), None);
    // A time that is no time, and a reset further off than the window is long, are no place in the window to read a pace from.
    assert_eq!(full_in_of(Period::Five, &over(60, "")), None);
    assert_eq!(full_in_of(Period::Five, &over(60, "soon")), None);
    assert_eq!(full_in_of(Period::Five, &over(60, "6h")), None);
    // It is not used further ahead of its time than the margin: 99% used with ten minutes left of the five hours is only about on its pace.
    assert_eq!(full_in_of(Period::Five, &over(99, "10m")), None);
    assert_eq!(full_in_of(Period::Five, &over(97, "20m")), None);
}

#[test]
fn the_line_under_the_blocks_is_said_only_for_a_window_that_goes_faster_and_has_no_line_of_its_own() {
    // The week says when it is full: nothing is said twice.
    assert!(!unexplained(&said(None, Some(over(80, "3d 12h")), None)));
    // A window marked as going faster whose numbers say no more than that (ten per cent used with the time at three tenths): the line that it always had, once.
    assert!(unexplained(&said(Some(over(10, "3h 30m")), None, None)));
    assert!(unexplained(&said(Some(over(10, "3h 30m")), Some(over(10, "3h 30m")), None)));
    // Of two windows that go faster the one that has no line of its own is what the line under the blocks is for.
    assert!(unexplained(&said(Some(over(10, "3h 30m")), Some(over(80, "3d 12h")), None)));
    // Nothing goes faster than its time.
    assert!(!unexplained(&said(Some(on(60, "3h")), Some(on(80, "3d 12h")), None)));
    assert!(!unexplained(&said(None, None, None)));
}

// MENDED to the new fact: a section has no frame, so the line that says when a window is full stands in its section with the room of the section (`SECTION_GAP`), and the one line under the sections has
// the gap of the column (`GAP`): they are two heights now, and each is measured against the same windows with the pace turned off, so that the words of a section (which may wrap) are the same on both sides.
#[test]
fn the_height_counts_a_line_in_each_section_that_has_one_and_the_line_under_the_sections_once() {
    let (in_section, under) = (SECTION_GAP + card_kit::NOTE_LINE, GAP + card_kit::NOTE_LINE);
    let quiet = height(&said(Some(on(60, "3h")), Some(on(80, "3d 12h")), None));
    // The week goes faster and says when it is full: its section is one line taller, and nothing is added under the sections.
    assert!(same(height(&said(Some(on(60, "3h")), Some(over(80, "3d 12h")), None)) - quiet, in_section));
    // Both say it: a line in each section.
    assert!(same(height(&said(Some(over(60, "3h")), Some(over(80, "3d 12h")), None)) - quiet, 2.0 * in_section));
    // A window that goes faster and says no more than that: the one line under the sections, however many say it.
    let calm = height(&said(Some(on(10, "3h 30m")), Some(on(80, "3d 12h")), None));
    assert!(same(height(&said(Some(over(10, "3h 30m")), Some(on(80, "3d 12h")), None)) - calm, under));
    let both = height(&said(Some(on(10, "3h 30m")), Some(on(10, "3h 30m")), None));
    assert!(same(height(&said(Some(over(10, "3h 30m")), Some(over(10, "3h 30m")), None)) - both, under));
    // One of each is a line in the section and the line under the sections.
    assert!(same(height(&said(Some(over(10, "3h 30m")), Some(over(80, "3d 12h")), None)) - calm, in_section + under));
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
