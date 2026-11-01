//! The width of a tab when the strip fills its room (`tabs_fill`, `build117` t4, `fill_width`): one width for all of them, from the least a tab has
//! in the strip to its most, in whole points, with a little room kept free, and nothing at all where the tabs do not fit (the strip's own cells,
//! `cell_width`, are not touched). The window's part (the chips, the plus, the gap of a carried tab) is `workspace/tabs_fill_tests.rs`.

use super::*;

#[test]
fn no_tab_or_no_room_has_nothing_to_stretch() {
    assert_eq!(fill_width(800.0, 0), None, "no tab");
    assert_eq!(fill_width(0.0, 3), None, "no room measured yet");
    assert_eq!(fill_width(-5.0, 1), None, "a room that is less than nothing");
    assert_eq!(fill_width(CROWDED_WIDTH, 1), None, "what is kept free leaves less than the least of a tab");
    assert_eq!(fill_width(CROWDED_WIDTH + FILL_KEEPS - 0.5, 1), None, "half a point short of the least");
    assert_eq!(fill_width(CROWDED_WIDTH + FILL_KEEPS, 1), Some(CROWDED_WIDTH), "exactly the least");
}

#[test]
fn a_room_wide_enough_for_the_most_gives_every_tab_the_most_however_few_there_are() {
    assert_eq!(fill_width(1000.0, 1), Some(FILL_MOST));
    assert_eq!(fill_width(1000.0, 2), Some(FILL_MOST));
    assert_eq!(fill_width(10_000.0, 3), Some(FILL_MOST));
}

#[test]
fn tabs_that_fit_share_the_room_in_whole_points_with_what_is_kept_free_to_spare() {
    // Four tabs in 600 points: 576 are shared, (576 + 4) / 4 - 4 = 141 for each, and 4 * 141 + 3 * 4 = 576 is all of it.
    assert_eq!(fill_width(600.0, 4), Some(141.0));
    // A room that is not a whole share leaves the rest free, never a tab a point too wide.
    assert_eq!(fill_width(603.0, 4), Some(141.0));
    assert_eq!(fill_width(604.0, 4), Some(142.0));
}

#[test]
fn the_tabs_and_the_gaps_between_them_and_what_is_kept_free_never_pass_the_room_and_a_point_more_would() {
    let mut answered = 0;
    for room in (100..2400).step_by(7) {
        let room = room as f32;
        for count in 1..40 {
            let Some(each) = fill_width(room, count) else { continue };
            answered += 1;
            assert!((CROWDED_WIDTH..=FILL_MOST).contains(&each), "{count} tabs in {room}: {each} is out of the least and the most");
            assert_eq!(each, each.floor(), "{count} tabs in {room}: a whole number of points");
            let used = count as f32 * each + (count - 1) as f32 * GAP;
            assert!(used + FILL_KEEPS <= room + 0.001, "{count} tabs of {each} in {room} pass the room");
            if each < FILL_MOST {
                assert!(used + count as f32 + FILL_KEEPS > room, "{count} tabs in {room}: one point more for each would still have fitted");
            }
        }
    }
    assert!(answered > 500, "the grid has to ask something: {answered}");
}

#[test]
fn tabs_that_do_not_fit_at_the_least_are_in_the_strips_own_cells_and_never_filled() {
    // Five tabs at the least are 5 * 120 + 4 * 4 = 616 points, with 24 kept free.
    assert_eq!(fill_width(639.0, 5), None);
    assert_eq!(fill_width(640.0, 5), Some(CROWDED_WIDTH));
    assert_eq!(fill_width(10_000.0, 500), None, "a hundred tabs and more are the crowded strip's");
    assert_eq!(fill_width(10_000.0, usize::MAX / 1024), None, "a count that cannot be asked for does not overflow");
}

#[test]
fn where_the_fill_answers_the_crowded_rule_has_nothing_to_say_and_never_the_other_way_round() {
    for room in (100..2400).step_by(11) {
        let room = room as f32;
        for count in 1..60 {
            if fill_width(room, count).is_some() {
                assert_eq!(cell_width(room, count), None, "{count} tabs in {room} are filled and in cells at once");
                assert_eq!(strip_cell(room, 0.0, 0.0, count), None);
            }
            if cell_width(room, count).is_some() {
                assert_eq!(fill_width(room, count), None, "{count} tabs in {room} are in cells and filled at once");
            }
        }
    }
}
