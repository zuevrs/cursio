//! The title row of the list is brought by the very top of the window alone, and after a short wait (`reveal::Zone::with_strip`, `reveal::Wait`, his A1234c, 2026-12-03: «когда я пытаюсь на
//! него навести - постоянно вылезает светофор и он уплывает»): a pointer that comes to the chip of the projects, or only crosses the top on its way, brings nothing and drops nothing. The rule
//! alone, with no window: a pointer, a moment and a clock.

use super::reveal::*;
use crate::testkit::small::ms;
use std::time::Instant;

/// The band of the title row in a window 900 wide: the row's 44 points, brought by its top 8 only.
fn row() -> Zone {
    Zone::across(900.0, 44.0).with_strip(8.0)
}

fn free(zone: Zone) -> Moment {
    Moment { zone, free: true, pressed: false, held: false, covered: false }
}

#[test]
fn a_pointer_that_comes_to_what_stands_under_the_row_brings_nothing_however_long_it_stays() {
    let mut pill = Pill::default();
    // The chip of the projects stands from the strip's foot down, where the row's buttons come: pointing at it is not asking for them.
    for y in [8.0, 12.0, 26.0, 43.9, 44.0 + ZONE_MARGIN - 0.5] {
        pill.point(Some((60.0, y)));
        for _ in 0..3 {
            assert!(!pill.settle(&free(row())), "the pointer {y} points down the window brings nothing");
        }
    }
}

#[test]
fn the_very_top_brings_the_row_and_the_band_and_its_margin_keep_it_where_the_strip_does_not() {
    let mut pill = Pill::default();
    pill.point(Some((60.0, 7.9)));
    assert!(pill.settle(&free(row())), "the strip is the top 8 points");
    // The pointer goes down to the buttons, over what stands under them: the row is kept all the way to the foot of the margin, which is where it was kept before.
    for y in [8.0, 26.0, 43.9, 44.0 + ZONE_MARGIN - 0.5] {
        pill.point(Some((60.0, y)));
        assert!(pill.settle(&free(row())), "{y} points down is in the row's reach");
    }
    pill.point(Some((60.0, 44.0 + ZONE_MARGIN)));
    assert!(!pill.settle(&free(row())), "and it goes past the margin, as it did");
    // It is as wide as the window and no wider.
    pill.point(Some((899.9, 3.0)));
    assert!(pill.settle(&free(row())));
    pill.point(Some((900.0, 3.0)));
    assert!(!pill.settle(&free(row())), "the window's own width");
}

#[test]
fn a_press_in_the_band_is_on_the_rows_own_place_whether_the_strip_is_the_whole_of_it_or_not() {
    let mut pill = Pill::default();
    pill.point(Some((60.0, 3.0)));
    assert!(pill.settle(&free(row())));
    pill.point(Some((60.0, 30.0)));
    pill.press(&free(row()));
    assert!(pill.is_up(), "a press on a button of the row, under the strip, does not put the row away before the button has its press");
    pill.point(Some((60.0, 200.0)));
    pill.press(&free(row()));
    assert!(!pill.is_up(), "a press on the panes does");
}

#[test]
fn a_strip_is_never_taller_than_its_band_or_nothing_and_a_band_without_one_is_brought_all_over() {
    assert_eq!(Zone::across(900.0, 44.0).with_strip(100.0).bring, 44.0, "no taller than the band");
    assert_eq!(Zone::across(900.0, 44.0).with_strip(0.0).bring, 1.0, "never none: a pointer has to be able to bring it");
    let whole = Zone::across(900.0, 44.0);
    assert!(whole.in_strip(Some((10.0, 43.9))) && !whole.in_strip(Some((10.0, 44.0))), "the corner's pill and the bar's row are brought by all of their band");
    assert!(!row().in_strip(None), "no pointer brings nothing");
}

#[test]
fn the_wait_is_a_fifth_of_a_second_going_in_and_two_fifths_going_out() {
    assert_eq!((ROW_COME_AFTER, ROW_GO_AFTER), (ms(200), ms(400)));
}

#[test]
fn the_row_comes_after_the_pointer_has_stayed_in_the_strip_and_not_before() {
    let start = Instant::now();
    let mut wait = Wait::default();
    assert!(!wait.settle(false, start) && !wait.waiting(), "a row that is away and wanted away waits for nothing");
    assert!(!wait.settle(true, start), "the moment the pointer is in the strip nothing is drawn yet");
    assert!(wait.waiting(), "and a frame is wanted to see the wait out");
    assert!(!wait.settle(true, start + ROW_COME_AFTER - ms(1)), "a millisecond short");
    assert!(wait.settle(true, start + ROW_COME_AFTER), "its time is out");
    assert!(!wait.waiting(), "and nothing waits any more");
}

#[test]
fn a_pointer_that_only_crosses_the_strip_brings_nothing_and_the_count_begins_again_when_it_comes_back() {
    let start = Instant::now();
    let mut wait = Wait::default();
    wait.settle(true, start);
    assert!(!wait.settle(false, start + ms(150)), "it left before the wait was out: the row never came");
    assert!(!wait.waiting(), "and nothing is counted");
    assert!(!wait.settle(true, start + ms(160)), "it is back: the count begins again");
    assert!(!wait.settle(true, start + ms(160) + ROW_COME_AFTER - ms(1)), "from the second coming and not from the first");
    assert!(wait.settle(true, start + ms(160) + ROW_COME_AFTER));
}

#[test]
fn the_row_goes_after_the_pointer_has_been_away_for_its_time_and_a_pointer_that_slips_out_and_back_loses_nothing() {
    let start = Instant::now();
    let mut wait = Wait::default();
    wait.put(true);
    assert!(wait.settle(false, start), "the moment the pointer leaves the row is still drawn");
    assert!(wait.waiting());
    assert!(wait.settle(false, start + ROW_GO_AFTER - ms(1)));
    assert!(!wait.settle(false, start + ROW_GO_AFTER), "gone when the time is out");
    // Slipped out and back before the time.
    wait.put(true);
    wait.settle(false, start + ms(1_000));
    assert!(wait.settle(true, start + ms(1_300)), "it was back in time: the row stayed");
    assert!(!wait.waiting());
    assert!(wait.settle(false, start + ms(1_301)));
    assert!(wait.settle(false, start + ms(1_301) + ROW_GO_AFTER - ms(1)), "and going is counted from the second leaving");
}

#[test]
fn a_row_that_is_put_stands_with_nothing_waiting_whatever_it_waited_for() {
    let start = Instant::now();
    let mut wait = Wait::default();
    wait.settle(true, start);
    wait.put(true);
    assert!(!wait.waiting());
    assert!(wait.settle(true, start), "a glance of a key, a first frame and a window that does not move have it up at once");
    wait.put(false);
    assert!(!wait.settle(false, start), "and away at once");
}

#[test]
fn a_clock_that_goes_back_waits_no_longer_and_never_panics() {
    let base = Instant::now() + ms(10_000);
    let mut wait = Wait::default();
    wait.settle(true, base);
    assert!(!wait.settle(true, base - ms(50)), "an earlier time is no time passed");
    assert!(wait.settle(true, base + ROW_COME_AFTER));
}
