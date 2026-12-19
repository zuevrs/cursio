//! How big the list behind the overflow may be in a window that is short of room (`list_limits`). The library keeps a popup a few points from the edge of the window, and a popup that is wider or taller than
//! the window leaves is put against the near edge and left to run out of the far one: the end of every row, or the last rows, stand outside the window and cannot be reached. So at no interface size is the list
//! wider or taller than its window has room for, and where the window has room it is what it always was. Where a row is really inside the window is read from the window itself (`window_tests/overflow_reach.rs`).

use super::*;
use crate::config::{Density, UiScale};

/// The interface size of this thread is put back when the test that changed it ends, whether it ended well or not.
struct Scaled;

impl Scaled {
    fn at(percent: u32) -> Self {
        crate::scale::set(UiScale(percent), Density::Comfortable);
        Scaled
    }
}

impl Drop for Scaled {
    fn drop(&mut self) {
        crate::scale::set(UiScale(UiScale::WHOLE), Density::Comfortable);
    }
}

const SIZES: [u32; 4] = [UiScale::LEAST, UiScale::WHOLE, 125, UiScale::MOST];

/// The least that a window is across, in real points, for the list to have a room that is its own and not the floor: its floor and the edge that the library keeps on both sides.
fn narrowest_with_room() -> u32 {
    (crate::scale::lens(LIST_FLOOR) + 2.0 * POPUP_EDGE).ceil() as u32
}

#[test]
fn the_list_is_never_wider_or_taller_than_the_window_leaves_room_for_at_any_interface_size() {
    for percent in SIZES {
        let _scaled = Scaled::at(percent);
        for real in narrowest_with_room()..=1600 {
            let window = real as f32;
            let design = crate::scale::design(window);
            let (least, most, high) = list_limits(design, design);
            assert!(least <= most, "the least is not more than the most at {window} real points and {percent} per cent: {least} {most}");
            for (side, size) in [("wide", most), ("high", high)] {
                let drawn = crate::scale::lens(size);
                assert!(drawn + 2.0 * POPUP_EDGE <= window + 0.5, "the list is not more {side} than the window at {window} real points and {percent} per cent: {drawn} real points");
            }
        }
    }
}

#[test]
fn where_the_window_has_room_the_list_is_what_it_always_was_and_where_it_has_less_the_list_is_less() {
    for percent in SIZES {
        let _scaled = Scaled::at(percent);
        let edge = crate::scale::design(POPUP_EDGE);
        // A point more than the widest and the tallest list ask for, on every side: nothing is cut.
        let (across, down) = (LIST_MOST + 2.0 * edge + 1.0, LIST_HIGH + 2.0 * edge + 1.0);
        assert_eq!(list_limits(across, down), (LIST_LEAST, LIST_MOST, LIST_HIGH), "a window with room has the list as it was at {percent} per cent");
        assert_eq!(list_limits(5.0 * across, 5.0 * down), (LIST_LEAST, LIST_MOST, LIST_HIGH), "and a bigger one too at {percent} per cent");
        // A window a point and more too narrow for the widest list cuts its width and leaves its height; one too low for the tallest does the opposite.
        let (_, most, high) = list_limits(across - 2.0, down);
        assert!(most < LIST_MOST && high == LIST_HIGH, "a narrow window cuts the width alone at {percent} per cent: {most} {high}");
        let (_, most, high) = list_limits(across, down - 2.0);
        assert!(most == LIST_MOST && high < LIST_HIGH, "a low window cuts the height alone at {percent} per cent: {most} {high}");
    }
}

#[test]
fn a_window_with_no_room_for_a_list_has_the_floor_and_never_a_list_of_nothing() {
    for percent in SIZES {
        let _scaled = Scaled::at(percent);
        for side in [0.0, 1.0, 20.0, 60.0] {
            let (least, most, high) = list_limits(side, side);
            assert!(least > 0.0 && most >= least && high > 0.0, "{side} points across and down at {percent} per cent: {least} {most} {high}");
            assert!(least <= LIST_FLOOR && most <= LIST_FLOOR && high <= LIST_FLOOR, "the floor is the most that such a window gives: {least} {most} {high}");
        }
    }
}
