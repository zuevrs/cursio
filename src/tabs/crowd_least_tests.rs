//! How wide a tab of a crowd is at least (`tabs::crowd_least`): the same nine letters as ever where a title is long, and less where every title of the strip is short, so that the strip shows as
//! many whole tabs as there is room for. The tests are of the arithmetic: how a chip looks is a picture's.

use super::*;

#[test]
fn a_strip_with_nothing_to_measure_keeps_the_rule_as_it_was() {
    assert_eq!(crowd_least(&[]), CROWDED_WIDTH);
}

#[test]
fn one_long_title_keeps_the_least_of_a_crowd() {
    assert_eq!(crowd_least(&[88.0, 96.0, 260.0]), CROWDED_WIDTH, "a long title is cut at the same width wherever it stands");
    assert_eq!(crowd_least(&[CROWDED_WIDTH]), CROWDED_WIDTH);
}

#[test]
fn short_titles_ask_for_what_the_longest_of_them_needs_and_never_less_than_a_chip() {
    assert_eq!(crowd_least(&[96.0, 101.0, 99.0]), 101.0);
    assert_eq!(crowd_least(&[40.0, 60.0]), MIN_WIDTH, "a chip is never narrower than its least");
}

#[test]
fn the_least_of_a_crowd_never_shrinks_as_a_title_grows() {
    let mut before = 0.0;
    for need in (40..=260).step_by(4) {
        let least = crowd_least(&[88.0, need as f32]);
        assert!(least >= before, "{before} then {least} at {need}");
        assert!((MIN_WIDTH..=CROWDED_WIDTH).contains(&least));
        before = least;
    }
}

#[test]
fn the_rule_that_was_is_the_rule_at_the_least_that_was() {
    for room in [0.0, 50.0, 119.0, 120.0, 250.0, 500.0, 760.0, 1200.0] {
        for count in 0..14 {
            assert_eq!(cell_width_for(room, count, CROWDED_WIDTH), cell_width(room, count), "{count} in {room}");
            assert_eq!(strip_cell_for(room, 0.0, 40.0, count, CROWDED_WIDTH), strip_cell(room, 0.0, 40.0, count), "{count} in {room}");
        }
    }
    let pins = [false, false, true, false, false, false];
    for width in [200.0, 400.0, 520.0, 700.0] {
        assert_eq!(shown_in_strip_for(&pins, 3, width, 1.0, CROWDED_WIDTH), shown_in_strip(&pins, 3, width, 1.0), "{width}");
    }
}

#[test]
fn short_titles_fit_more_whole_tabs_in_the_same_room_and_no_count_is_forced() {
    // Four tabs, each of which needs about 100 points: where nine letters ask for 120, a room of 330 holds three whole tabs and not two.
    let (room, count) = (330.0, 4);
    let old = cell_width_for(room, count, CROWDED_WIDTH).expect("four tabs of 120 do not fit in 330");
    let new = cell_width_for(room, count, crowd_least(&[100.0; 4])).expect("four tabs of 100 do not fit in 330 either");
    let held = |cell: f32| ((room + GAP) / (cell + GAP)).round() as usize;
    assert_eq!(held(old), 2);
    assert_eq!(held(new), 3);
    assert!(new >= 100.0, "the tabs that are shown are whole: {new}");
    // Room for all of them is no cell at all: nothing is shared out when nothing has to be.
    assert_eq!(cell_width_for(440.0, count, crowd_least(&[100.0; 4])), None);
    // A room that holds one whole tab and no second one is one tab, not two cut ones.
    assert!(cell_width_for(150.0, count, crowd_least(&[100.0; 4])).is_some_and(|cell| cell >= 100.0));
}

#[test]
fn the_tabs_that_fold_away_are_the_ones_that_do_not_fit_at_their_own_least() {
    // Four project tabs of short names in a room of 330: three stay, the front one among them, and the order in which the others fold away is the one it was (the last first).
    let pins = [true, true, true, true];
    let shown = shown_in_strip_for(&pins, 3, 330.0, 1.0, crowd_least(&[100.0; 4]));
    assert_eq!(shown, vec![0, 1, 3]);
    let old = shown_in_strip(&pins, 3, 330.0, 1.0);
    assert_eq!(old, vec![0, 3], "nine letters each held two");
}
